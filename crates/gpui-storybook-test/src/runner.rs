use super::*;
use gpui_storybook_core::registry::{PreparedStory, RegisteredStoryMetadata};

pub(super) struct PlannedStory {
    descriptor: StoryDescriptor,
    metadata: RegisteredStoryMetadata,
    pub(super) prepared: PreparedStory,
}

/// Headless story runner with fresh-context isolation for every case.
/// Theme, controls, and case configuration are installed before story activation.
#[derive(Clone, Debug, Default)]
pub struct HeadlessStoryRunner {
    config: RunnerConfig,
}

/// A runner bound to a baseline store and a check or update policy.
///
/// Reuse the same run for single captures and matrices. Each case still gets
/// a fresh story context. Creating the run performs no I/O.
///
/// ```no_run
/// use gpui_storybook_test::{
///     BaselineStore, BaselineTolerance, CaptureMatrix, CaptureRequest, HeadlessStoryRunner,
/// };
///
/// let runner = HeadlessStoryRunner::default();
/// let store = BaselineStore::new("tests/baselines");
/// let checks = runner.check_baselines(&store, BaselineTolerance::exact());
/// let capture = checks.capture(CaptureRequest::new("my-stories-ButtonStory"))?;
/// assert!(capture.visual_match());
/// let report = checks.run_matrix(&CaptureMatrix::new().story("my-stories-MenuStory"))?;
/// assert!(report.passed, "{report:#?}");
/// # Ok::<(), gpui_storybook_test::StorybookTestError>(())
/// ```
#[derive(Clone, Debug)]
#[must_use = "call capture or run_matrix to execute the baseline run"]
pub struct BaselineRun<'a> {
    runner: &'a HeadlessStoryRunner,
    store: &'a BaselineStore,
    policy: BaselinePolicy,
}

impl BaselineRun<'_> {
    /// Captures one request using the bound store and policy.
    pub fn capture(&self, request: CaptureRequest) -> Result<CaptureReport, StorybookTestError> {
        self.runner
            .capture_with_baseline(request, Some(self.store), self.policy.clone())
    }

    /// Executes a matrix and retains per-case failures in the report.
    /// Check [`MatrixReport::passed`] even when the call returns `Ok`.
    pub fn run_matrix(&self, matrix: &CaptureMatrix) -> Result<MatrixReport, StorybookTestError> {
        self.runner
            .run_matrix(matrix, Some(self.store), self.policy.clone())
    }
}

impl HeadlessStoryRunner {
    /// Creates a runner with the default text fallback and settle count.
    pub fn new(config: RunnerConfig) -> Self {
        Self { config }
    }

    /// Returns the runner configuration.
    pub fn config(&self) -> &RunnerConfig {
        &self.config
    }

    /// Discovers and validates all registered stories.
    pub fn discover(&self) -> Result<Vec<StoryDescriptor>, StorybookTestError> {
        discover_stories_checked()
    }

    /// Opens a fresh story context without capturing it.
    pub fn open(&self, request: CaptureRequest) -> Result<PortableStory, StorybookTestError> {
        let case = self.request_case(request)?;
        self.open_case(case)
    }

    /// Captures one request without touching visual baselines.
    pub fn capture(&self, request: CaptureRequest) -> Result<CaptureReport, StorybookTestError> {
        self.capture_with_baseline(request, None, BaselinePolicy::Ignore)
    }

    /// Prepares a comparison run. Checks require a store and keep actual
    /// output separate from accepted PNGs.
    ///
    /// ```compile_fail,E0308
    /// use gpui_storybook_test::{BaselineTolerance, HeadlessStoryRunner};
    /// let runner = HeadlessStoryRunner::default();
    /// let _ = runner.check_baselines(None, BaselineTolerance::exact());
    /// ```
    pub fn check_baselines<'a>(
        &'a self,
        store: &'a BaselineStore,
        tolerance: BaselineTolerance,
    ) -> BaselineRun<'a> {
        BaselineRun {
            runner: self,
            store,
            policy: BaselinePolicy::check(tolerance),
        }
    }

    /// Prepares an explicit acceptance run. Each successful capture replaces
    /// its accepted PNG in the supplied store.
    ///
    /// ```compile_fail,E0308
    /// use gpui_storybook_test::HeadlessStoryRunner;
    /// let runner = HeadlessStoryRunner::default();
    /// let _ = runner.update_baselines(None);
    /// ```
    pub fn update_baselines<'a>(&'a self, store: &'a BaselineStore) -> BaselineRun<'a> {
        BaselineRun {
            runner: self,
            store,
            policy: BaselinePolicy::Update,
        }
    }

    /// Captures one request and applies an explicit visual baseline policy.
    ///
    /// Both checks and updates require a store. If supplied, the output path
    /// must be distinct from the accepted PNG during a check. An update can
    /// target the accepted PNG directly through the store's staged replacement.
    /// Use [`Self::check_baselines`] or [`Self::update_baselines`] to require
    /// the store at compile time.
    pub fn capture_with_baseline(
        &self,
        request: CaptureRequest,
        baseline_store: Option<&BaselineStore>,
        baseline_policy: BaselinePolicy,
    ) -> Result<CaptureReport, StorybookTestError> {
        let case = self.request_case(request)?;
        self.capture_case(case, baseline_store, baseline_policy)
    }

    /// Expands and executes a matrix, preserving each case's failure as typed
    /// report data so one bad story does not hide adjacent cases.
    /// Use [`BaselineRun::run_matrix`] to bind the store before execution.
    pub fn run_matrix(
        &self,
        matrix: &CaptureMatrix,
        baseline_store: Option<&BaselineStore>,
        baseline_policy: BaselinePolicy,
    ) -> Result<MatrixReport, StorybookTestError> {
        let discovered = self.discover()?;
        let cases = matrix.expand(&discovered)?;
        let mut reports = Vec::with_capacity(cases.len());
        for case in cases {
            let request = case.request();
            match self.capture_case(case.clone(), baseline_store, baseline_policy.clone()) {
                Ok(capture) => reports.push(CaseReport::passed(case.id, request, capture)),
                Err(error) => reports.push(CaseReport::failed_with_error(case.id, request, &error)),
            }
        }
        let passed = reports.iter().all(|report| {
            matches!(
                report.status,
                CaseStatus::Passed | CaseStatus::BaselineUpdated
            )
        });
        Ok(MatrixReport {
            cases: reports,
            passed,
        })
    }

    pub(super) fn request_case(
        &self,
        request: CaptureRequest,
    ) -> Result<CaptureCase, StorybookTestError> {
        let route_id = request.validate()?;
        let id = request.id();
        let controls = ControlCase::new("request", request.controls.clone());
        controls.validate()?;
        Ok(CaptureCase {
            id,
            story_key: request.story_key,
            route_id,
            route: request.route,
            viewport: request.viewport,
            presentation: request.presentation,
            theme: request.theme,
            language: request.language,
            controls,
            output_path: request.output_path,
            settle_frames: request.settle_frames,
            performance: request.performance,
        })
    }

    fn open_case(&self, case: CaptureCase) -> Result<PortableStory, StorybookTestError> {
        let plan = self.plan_story(&case.story_key)?;
        self.open_planned(case, plan)
    }

    pub(super) fn plan_story(&self, key: &str) -> Result<PlannedStory, StorybookTestError> {
        let descriptor = self
            .discover()?
            .into_iter()
            .find(|story| story.key() == key)
            .ok_or_else(|| StorybookTestError::StoryNotFound {
                key: key.to_owned(),
            })?;
        let entry = descriptor
            .entry()
            .ok_or_else(|| StorybookTestError::StoryNotExecutable {
                key: key.to_owned(),
            })?;
        Ok(PlannedStory {
            descriptor,
            metadata: entry.metadata(),
            prepared: entry.prepare(),
        })
    }

    pub(super) fn open_planned(
        &self,
        case: CaptureCase,
        plan: PlannedStory,
    ) -> Result<PortableStory, StorybookTestError> {
        let PlannedStory {
            descriptor,
            metadata,
            prepared,
        } = plan;
        validate_case_configuration(&case, &self.config)?;

        #[cfg(not(feature = "performance"))]
        if case.performance.is_some() {
            return Err(StorybookTestError::PerformanceUnavailable);
        }

        let mut context = self.config.headless_context();

        context.update(|app| {
            initialize_portable_story_app(app)?;
            if let Some(initializer) = &self.config.app_initializer {
                initializer(app);
            }
            Ok::<_, StorybookTestError>(())
        })?;

        let mut setup_error = None;
        let viewport = size(
            px(case.viewport.width as f32),
            px(case.viewport.height as f32),
        );
        let window = context
            .open_window(viewport, |window, app| {
                let story = prepared.create(window, app);
                story.update(app, |story, cx| {
                    story.section = descriptor.metadata.section.clone().map(Into::into);
                    story.set_registration_metadata(metadata);
                    story.set_presentation(StoryPresentation {
                        viewport: viewport_preset(&case.viewport),
                        background: case.presentation.background,
                    });
                    cx.notify();
                });

                apply_builtin_theme(&case.theme, window, app);
                setup_error =
                    apply_controls_to_story(&story, &case.story_key, &case.controls.values, app)
                        .and_then(|()| {
                            if let Some(configurator) = &self.config.case_configurator {
                                configurator(&case, &story, window, app).map_err(|message| {
                                    StorybookTestError::CaseConfiguration {
                                        axis: configuration_axis(&case),
                                        message,
                                    }
                                })?;
                            }
                            use gpui_kit::component::dock::BasePanel as _;
                            story.update(app, |story, cx| story.set_active(true, window, cx));
                            Ok(())
                        })
                        .err();
                story
            })
            .map_err(headless_error)?;
        if let Some(error) = setup_error {
            return Err(error);
        }
        let story = window.entity(&context).map_err(headless_error)?;
        Ok(PortableStory {
            context,
            window,
            story,
            descriptor,
            case,
            route_capture: self.config.route_capture.clone(),
        })
    }

    fn capture_case(
        &self,
        case: CaptureCase,
        baseline_store: Option<&BaselineStore>,
        baseline_policy: BaselinePolicy,
    ) -> Result<CaptureReport, StorybookTestError> {
        let store = || baseline_store.ok_or(StorybookTestError::BaselineStoreRequired);
        let output_is_baseline = match &baseline_policy {
            BaselinePolicy::Ignore => false,
            BaselinePolicy::Check { tolerance } => {
                let path = store()?.path_for(&case.id);
                tolerance.validate()?;
                if let Some(output) = &case.output_path
                    && output_aliases_baseline(output, &path)?
                {
                    return Err(StorybookTestError::InvalidCase {
                        field: "output_path".to_owned(),
                        message: format!(
                            "capture output would overwrite baseline {}",
                            path.display()
                        ),
                    });
                }
                false
            },
            BaselinePolicy::Update => {
                let path = store()?.path_for(&case.id);
                match &case.output_path {
                    Some(output) => output_aliases_baseline(output, &path)?,
                    None => false,
                }
            },
        };

        let performance_options = case.performance.clone();
        let settle_frames = effective_settle_frames(
            case.settle_frames,
            self.config.settle_frames,
            performance_options.as_ref(),
        );
        let mut story = self.open_case(case.clone())?;
        story.settle(settle_frames)?;
        let image = story.capture_image()?;
        let output_path = case.output_path.clone();
        if let Some(path) = &output_path
            && !output_is_baseline
        {
            write_png(path, &image)?;
        }
        let controls = story.control_snapshots()?;
        let story_snapshot = story.story_snapshot()?;
        #[cfg(feature = "performance")]
        let performance = performance_options
            .as_ref()
            .map(|_| story.performance_report())
            .transpose()?;
        #[cfg(not(feature = "performance"))]
        let performance: Option<PerformanceReport> = None;

        let baseline = match baseline_policy {
            BaselinePolicy::Ignore => None,
            BaselinePolicy::Check { tolerance } => {
                Some(store()?.check(&case.id, &image, tolerance)?)
            },
            BaselinePolicy::Update => {
                let updated = store()?.update(&case.id, &image)?;
                // The atomic rename can leave a separate hard link pointing at the old PNG.
                if output_is_baseline
                    && let Some(output) = &output_path
                    && !output_aliases_baseline(output, &updated.path)?
                {
                    write_png(output, &image)?;
                }
                Some(updated)
            },
        };

        let report = CaptureReport {
            id: case.id,
            story: story_snapshot,
            route_id: case.route_id,
            viewport: case.viewport,
            presentation: case.presentation,
            theme: case.theme,
            language: case.language,
            controls,
            output_path,
            width: image.width(),
            height: image.height(),
            baseline,
            performance,
        };

        if let (Some(options), Some(performance)) =
            (performance_options, report.performance.as_ref())
            && let Some(budget) = options.budget
            && let Err(failure) = performance.check(&budget)
        {
            return Err(StorybookTestError::PerformanceBudgetExceeded {
                failure: Box::new(failure),
                capture: Box::new(report),
            });
        }
        Ok(report)
    }
}
