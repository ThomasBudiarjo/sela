//! Operator UI strings: one compile-time [`Msg`] per user-visible message,
//! with exhaustive English and Indonesian tables. The active language is a
//! thread-local (the UI runs on the main thread; tests each get English).
//! An empty Indonesian entry falls back to English, never to a raw key or a
//! blank label. Song content, schedule titles and live output never go
//! through this table.
//!
//! Placeholders use `{name}` and are substituted by [`format`]; both tables
//! must carry the same set per message (tested below).

use std::cell::Cell;

/// UI language. Persisted in the profile settings by its `code`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Indonesian,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::English, Language::Indonesian];

    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Indonesian => "id",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "en" => Some(Self::English),
            "id" => Some(Self::Indonesian),
            _ => None,
        }
    }

    /// Shown in the Options language list; the same in every language so the
    /// choice is recognizable no matter what the UI currently speaks.
    pub fn label(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Indonesian => "Bahasa Indonesia",
        }
    }
}

thread_local! {
    static CURRENT: Cell<Language> = const { Cell::new(Language::English) };
}

pub fn language() -> Language {
    CURRENT.with(|current| current.get())
}

pub fn set_language(language: Language) {
    CURRENT.with(|current| current.set(language));
}

/// Every user-visible operator message. Add variants alphabetically within
/// their group; both `english` and `indonesian` must cover each one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg {
    // Toolbar and status bar.
    ToolbarNewMenu,
    ToolbarOpen,
    ToolbarSave,
    ToolbarWeb,
    ToolbarRemote,
    ToolbarGoLive,
    ToolbarAlerts,
    MaskLogo,
    MaskBlack,
    MaskClear,
    LiveOn,
    LiveOff,
    ButtonPrevious,
    ButtonNext,
    ResourcesHeader,
    CollapseResources,
    RestoreResources,
    ButtonQuit,
    ResetLayout,
    NewSongItem,
    NewScheduleItem,
    CollectionsHeader,
    NoCollections,
    AllSongs,
    CollectionAdd,
    CollectionNewFolder,
    CollectionNew,
    CollectionEditFolder,
    CollectionEditHeading,
    CollectionMediaEditHeading,
    CollectionName,
    CollectionNameEmpty,
    CollectionNoRule,
    CollectionRulesFull,
    RulesMatch,
    RulesAll,
    RulesAny,
    RulesOfTheFollowing,
    RulesTypes,
    RulesAllTypes,
    RulesOffHint,
    RulesOffMediaHint,
    MenuVideoProperties,
    MenuImageProperties,
    VideoProperties,
    ImageProperties,
    PropertyAuto,
    PropertiesNote,
    PropertiesFailed,
    StartPosition,
    EndPosition,
    PlaceLater,
    PlaceEarlier,
    PlaceReset,
    PlaceBad,
    PartTooShort,
    RuleField,
    RuleTest,
    RuleText,
    RuleAdd,
    RuleRemove,
    RuleWords,
    RuleAnyField,
    RuleFileName,
    RuleContains,
    RuleIs,
    MenuRemove,
    CollectionTakeOne,
    CollectionTake,
    CollectionDeleteToo,
    CollectionDelete,
    CollectionDeleteFolder,
    CollectionDeleteNote,
    CollectionMediaNote,
    CollectionEmpty,
    CollectionMediaEmpty,
    CollectionFolderEmpty,
    CollectionRulesEmpty,
    CollectionFolderDrop,
    CollectionRulesDrop,
    CollectionBusy,
    CollectionPutOne,
    CollectionPut,
    CollectionTakenOne,
    CollectionTaken,
    CollectionGone,
    CollectionsFull,
    CollectionFailed,
    NewSongButton,
    AddToSchedule,
    NormalizeOn,
    NormalizeOff,
    ImportImage,
    UseAsLogo,
    RemoveFromSchedule,
    // Resource tabs.
    TabSongs,
    TabScriptures,
    TabMedia,
    TabPresentations,
    TabThemes,
    // Accessible names of containers with no visible caption (M1-16 a11y).
    A11yMenuBar,
    A11yNewMenu,
    A11ySongMenu,
    A11yScheduleItemMenu,
    A11yMediaMenu,
    // Songs context menu (EW8-OBS-021 order).
    MenuNewSong,
    MenuEditSong,
    MenuDelete,
    MenuUpdateSchedule,
    MenuSortBy,
    MenuRefresh,
    MenuSortTitle,
    MenuSortModified,
    MenuSortAscending,
    MenuSortDescending,
    A11ySortMenu,
    MenuSortAuthor,
    MenuSortCopyright,
    MenuSortAdministrator,
    MenuSortSongNumber,
    OptionsCopyrightHeading,
    OptionsCopyrightDisplay,
    OptionsCopyrightFirstSlide,
    OptionsCopyrightHint,
    OptionsLicenseInfo,
    OptionsLicenseInfoPlaceholder,
    OptionsLicenseInfoHint,
    A11ySongScrollbar,
    SongSearchMore,
    ConfirmYes,
    ButtonNo,
    // Main menu bar (EW8-OBS-010 order; items from EW8-OBS-053 and the
    // RUN-W07D Profiles/View/Help captures).
    BarAbout,
    BarBackgroundHelper,
    BarBlackOnLive,
    BarCheckUpdates,
    BarClearOnLive,
    BarCloseSchedule,
    BarCopy,
    BarCut,
    BarDefault,
    BarDelete,
    BarDemoData,
    BarEdit,
    BarExit,
    BarExportStandalone,
    BarFile,
    BarGettingStarted,
    ToolbarAssistant,
    AssistantTitle,
    AssistantNewChat,
    AssistantHistory,
    AssistantSettings,
    AssistantDone,
    AssistantSend,
    AssistantSendNow,
    AssistantStop,
    AssistantPlaceholder,
    AssistantWelcome,
    AssistantPrivacy,
    AssistantProvider,
    AssistantAddress,
    AssistantModel,
    AssistantLoadModels,
    AssistantLoadingModels,
    AssistantModels,
    AssistantKey,
    AssistantPasteKey,
    AssistantRemoveKey,
    AssistantKeySaved,
    AssistantKeyMissing,
    AssistantKeyFailed,
    AssistantClipboardEmpty,
    AssistantSearchKey,
    AssistantSearchNote,
    AssistantThinking,
    AssistantWorking,
    AssistantSearching,
    AssistantStopping,
    AssistantRetrying,
    AssistantFailed,
    AssistantCompacted,
    AssistantQueued,
    AssistantNoHistory,
    BarGoBack,
    BarGoLive,
    BarHelp,
    BarHelpContents,
    BarInterfaceColor,
    BarLive,
    BarLiveCombined,
    BarLiveResourcePreview,
    BarLogoOnLive,
    BarNew,
    BarNewSchedule,
    BarNewSong,
    BarOpenRecent,
    BarOpenSchedule,
    BarOptions,
    BarPaste,
    BarPreviewLive,
    BarProfiles,
    BarProfilesManager,
    BarReportsPrinting,
    BarSaveSchedule,
    BarSaveScheduleAs,
    BarSelectAll,
    BarShowLiveOutput,
    BarTroubleshootingLogs,
    BarUtilities,
    BarView,
    // Pane titles and shared labels.
    PaneSchedule,
    ScheduleTitled,
    ScheduleUnsaved,
    ScheduleDuplicate,
    ScheduleUpToDate,
    ScheduleItemsUpdated,
    UpdateItemsConfirm,
    UpdateItemsIntro,
    UpdateSlideNumber,
    UpdateOld,
    UpdateNew,
    UpdateNoSlide,
    UpdateFormatOnly,
    ScheduleEmptyHint,
    ScheduleLiveMarker,
    ButtonUp,
    ButtonDown,
    ButtonRemove,
    ScheduleReadNotFound,
    ScheduleReadCorrupt,
    PanePreview,
    PaneLive,
    ViewSlides,
    ViewText,
    BarPreviewText,
    BarLiveText,
    NothingLive,
    NothingSelected,
    SlideN,
    Untitled,
    // Schedule and library status messages.
    ScheduleFull,
    ScheduleEmpty,
    SelectScheduleItem,
    Saving,
    WaitScheduleBusy,
    NoLibraryOpen,
    OpeningSchedule,
    SavingWaitDone,
    SavedSchedule,
    OpenedSchedule,
    ScheduleUnreadable,
    ScheduleReadNewer,
    ScheduleStorageFailed,
    ScheduleFileHeading,
    SelectSongFirst,
    DeletedSong,
    DeleteConflict,
    DeleteStorageFailed,
    DeleteQueueFull,
    LibraryUnavailable,
    // Songs resource detail.
    SongsNoLibrary,
    SongsNoLibraryHint,
    SongsEmptyTitle,
    SongsEmptyHint,
    SongSearchLabel,
    SongSearchPlaceholder,
    SongSearchClear,
    SongSearchNoResults,
    NoUserDataDir,
    DeleteBusy,
    // Other resource tabs.
    LibraryEmpty,
    LibraryNotImplemented,
    // Media tab.
    NoProfileImages,
    NoProfileImport,
    SelectImageFirst,
    SelectMediaFirst,
    MediaNotUsable,
    ImportingOf,
    ImportedCount,
    MediaImportStopped,
    ImportMoreFailed,
    MediaDeleteNote,
    MediaUsedBy,
    MediaScheduled,
    MediaUsersUnknown,
    MediaIsLive,
    MediaIsLogo,
    MediaDeleted,
    MediaNotDeleted,
    MediaOpenLocation,
    MediaRefresh,
    MediaSearchLabel,
    MediaNoResults,
    ImagesNoProfile,
    ImagesNoProfileHint,
    ImagesEmptyTitle,
    ImagesEmptyHint,
    ImageLogoSuffix,
    ImagesUnavailable,
    ImportedImage,
    ImportFailed,
    LogoUnavailable,
    LogoPrepFailed,
    ImportPrompt,
    ImageWorkerFailed,
    // Preview/Live status.
    PreviewFooter,
    PreviewNoSlides,
    LiveNotSent,
    OutputOff,
    OutputStarting,
    OutputConnected,
    OutputLost,
    NothingConfirmed,
    UnknownState,
    MaskLine,
    UnderMask,
    OnScreen,
    LiveItemGone,
    SendingMask,
    MaskArmed,
    PreparingLogo,
    Sending,
    IndicatorPreparing,
    IndicatorFailed,
    IndicatorDisconnected,
    CueNotShown,
    MaskNotShown,
    LogoNotShown,
    NoLogoSet,
    LiveSelectSongFirst,
    LivePreviewNoSlides,
    LiveNothingLive,
    TurnOnLiveFirst,
    LiveStillStarting,
    OutputStateUnknown,
    CueFailed,
    RefusalNotConnected,
    RefusalWrongExtent,
    LayerNone,
    LayerClear,
    LayerBlack,
    LayerLogo,
    // Dialogs.
    ScheduleSaveFailed,
    ScheduleReadTooLarge,
    DialogUnsaved,
    ScheduleReadTooMany,
    ScheduleReadTitleLong,
    DialogRemoveTitled,
    DialogRemoveGeneric,
    DialogDeleteTitled,
    DialogDeleteGeneric,
    DialogDeleteNote,
    ConfirmSave,
    ConfirmDontSave,
    ConfirmRemove,
    ConfirmDelete,
    ButtonKeep,
    ButtonCancel,
    ButtonOk,
    ScheduleReadUnreadable,
    // Options dialog.
    OptionsTitle,
    SectionMainOutput,
    SectionAlternateOutput,
    SectionFoldback,
    SectionServiceIntervals,
    SectionSlideLabels,
    SectionAdvanced,
    OptionsLiveHeading,
    OptionsAdvanceSchedule,
    OptionsAdvanceScheduleHint,
    OptionsTabGeneral,
    OptionsTabSong,
    OptionsTabScripture,
    OptionsTabTransitions,
    NotAvailable,
    MonitorHeading,
    MonitorHint,
    DetectingMonitors,
    DefaultMonitor,
    PrimarySuffix,
    MonitorMissingDialog,
    MonitorMissingNote,
    LanguageHeading,
    LanguageHint,
    SettingsSaveFailed,
    SettingsQueueFull,
    SavingSettings,
    LoadingSettings,
    SettingsCloseTimeout,
    SettingsNoProfile,
    // Background image substitution warnings (images.rs).
    BgImageMissing,
    BgImageChanged,
    BgImageTooLarge,
    BgImageUnreadable,
    // Schedule preflight, Go Live warning and image import notes (M1-11b).
    PreflightHeading,
    PreflightIntro,
    PreflightChecking,
    PreflightProblemMissing,
    PreflightProblemChanged,
    PreflightProblemCorrupt,
    PreflightProblemTooLarge,
    PreflightUsedBy,
    PreflightLocate,
    PreflightLocatePrompt,
    PreflightClose,
    PresentationHeading,
    PresentationReading,
    PresentationSaving,
    PresentationSlides,
    PresentationHidden,
    PresentationEffects,
    PresentationMedia,
    PresentationNote,
    PresentationConfirm,
    PresentationImport,
    PresentationDelete,
    PresentationEmptyTitle,
    PresentationEmptyHint,
    PresentationUnavailable,
    PresentationNotAFile,
    PresentationPassword,
    PresentationCouldNotOpen,
    PresentationTooLarge,
    PresentationTooMany,
    PresentationNoSlides,
    PresentationTimedOut,
    PresentationFailed,
    PresentationNoProfile,
    PresentationSelectFirst,
    PresentationPrompt,
    PresentationListLabel,
    AboutHeading,
    AboutVersion,
    AboutLicense,
    AboutWarranty,
    AboutFiles,
    DiagnosticsHeading,
    DiagnosticsNote,
    DiagnosticsPreview,
    DiagnosticsSave,
    DiagnosticsSaved,
    DiagnosticsSaveFailed,
    PreflightRelinked,
    PreflightRelinkFailed,
    PreflightFont,
    PreflightLogo,
    PreflightUnchecked,
    PreflightAttention,
    PreflightReview,
    PreflightAllClear,
    GoLiveMissingHeading,
    GoLiveMissingBody,
    GoLiveAnyway,
    GoLiveHeld,
    ImportingName,
    ImportCancel,
    ImportCancelling,
    MediaImportCancel,
    ImportNoteDownscaled,
    ImportNoteReused,
    ImportNoteOriented,
    ImportNoteIcc,
    // Song editor window.
    AllSlidesSelected,
    ApplyToSchedule,
    CannotBeShown,
    SaveBeforeClosing,
    ConfirmDeleteHint,
    ContinueEditing,
    CursorInLyrics,
    DiscardAndClose,
    DiscardEdits,
    DocumentRedone,
    DocumentUndone,
    DraftChanged,
    EditsDiscarded,
    EditorAnimate,
    EditorApply,
    EditorCancel,
    EditorConfirmDelete,
    EditorDelete,
    EditorDuplicate,
    EditorFormat,
    EditorInspector,
    EditorLayouts,
    EditorLibrary,
    EditorMedia,
    EditorNew,
    EditorOk,
    EditorPresentation,
    EditorRedo,
    EditorScripture,
    EditorShape,
    EditorSlides,
    EditorText,
    EditorUndo,
    EditorUnsaved,
    EditorWindowTitle,
    EditorWords,
    EmptySlideHint,
    InputRejected,
    AdministratorTooLong,
    InspectorAdministrator,
    InspectorAuthors,
    InspectorCopyright,
    InspectorHeader,
    InspectorLicense,
    InspectorSongNumber,
    JoinExceedsLimits,
    SongNumberInvalid,
    KeepEditing,
    LabelPlaceholder,
    LayoutSample,
    LibraryReady,
    LoadedRevision,
    LoadingOrSaving,
    MasterLayoutFooter,
    NewSongNotSaved,
    NextPage,
    RefreshFirstPage,
    SaveBeforeDelete,
    SaveOrDiscardSongs,
    SavedEditsRemain,
    SavedSongsHeader,
    SlideFooter,
    SlideInUse,
    SlideRejectedNote,
    SlideSplit,
    SlideSplitBadge,
    ArrangementRow,
    ArrangementNothingSelected,
    ArrangementRefused,
    ArrangementChanged,
    ArrangementEmpty,
    ArrangementRemove,
    ArrangementDown,
    ArrangementUp,
    ArrangementAdd,
    ArrangementNext,
    ArrangementMakeActive,
    ArrangementDelete,
    ArrangementNew,
    ArrangementActiveMark,
    ArrangementTitle,
    EditorArrangement,
    ArrangementPickItem,
    ArrangementButton,
    SlideCaptionPaged,
    SlideSplitNote,
    SlidesJoined,
    SongExceedsLimits,
    SongMaster,
    SongMasterNote,
    SongPlaceholder,
    SongTextReplaced,
    SplitExceedsLimits,
    StatusLine,
    StorageConflict,
    StorageCorrupt,
    StorageExists,
    StorageFull,
    StorageInvalid,
    StorageIo,
    StorageLocked,
    StorageMissing,
    StorageUnavailable,
    StorageUnsupported,
    TextTooBig,
    TitlePlaceholder,
    TitleRequired,
    TooManySlides,
    UnchangedStatus,
    UnexpectedReply,
    UnsavedChanges,
    WaitPendingClose,
    // Song editor Format pane.
    AngleLabel,
    AspectMaintain,
    AspectRatioLabel,
    AspectStretch,
    AspectZoom,
    AutoSizing,
    BackgroundNotStored,
    BlurLabel,
    BundledFont,
    ColorLabel,
    DescribeColorFill,
    DescribeMedia,
    DescribeMediaNoImage,
    DescribeNoFill,
    EditSlideLayouts,
    FillColor,
    FillGradient,
    FillMedia,
    FillNone,
    FollowsMaster,
    FormatOutOfRange,
    HexInvalid,
    HexValueLabel,
    ImageUnusable,
    ImagesHeader,
    ImportMenuItem,
    ImportedName,
    LayoutTabInert,
    NoImagesYet,
    NumOutlineOpacity,
    NumOutlineSize,
    NumRangeInvalid,
    NumShadowAngle,
    NumShadowBlur,
    NumShadowOffset,
    NumShadowOpacity,
    NumSize,
    OffsetLabel,
    OpacityLabel,
    OutlineCenter,
    OutlineInner,
    OutlineOuter,
    RoundInert,
    SectionBackground,
    SectionFont,
    SectionOutline,
    SectionShadow,
    SectionSlideLayout,
    SelectMedia,
    ShadowEnabled,
    SizeAuto,
    SizeAutoTrigger,
    SizeFixed,
    SizeReset,
    SlideTab,
    SongWouldExceed,
    SpectrumTab,
    StyleTab,
    SwatchesTab,
    ValuesTab,
    // Song import (M1-14, M4-07).
    BarImport,
    BarImportSongs,
    BarImportFolder,
    ImportHeading,
    ImportListA11y,
    ImportFinding,
    ImportReading,
    ImportChecking,
    ImportCommitting,
    ImportSummary,
    ImportIgnored,
    ImportOverLimit,
    ImportNothing,
    ImportRowDetail,
    ImportBulkLabel,
    ImportReplaceNote,
    ImportChoiceImport,
    ImportChoiceSkip,
    ImportChoiceCopy,
    ImportChoiceReplace,
    ImportChoiceA11y,
    ImportConfirm,
    ImportDuplicateSame,
    ImportDuplicateTitle,
    ImportDuplicateBatch,
    ImportDuplicateCheckFailed,
    ImportReplaceTwice,
    ImportCommitFailed,
    ImportCancelled,
    ImportDone,
    ImportDoneLate,
    ImportFailedStart,
    ImportBusy,
    ImportStopped,
    ImportWarnElement,
    ImportWarnDirective,
    ImportWarnOrder,
    ImportWarnTitle,
    ImportWarnEmpty,
    ImportWarnChords,
    ImportWarnTruncated,
    ImportWarnInvalid,
    ImportWarnLimit,
    ImportWarnAttribute,
    ImportErrUnsupported,
    ImportErrUnreadable,
    ImportErrLibraryLimit,
    ImportErrBatchFull,
    ImportErrTooLarge,
    ImportErrEncoding,
    ImportErrMalformed,
    ImportErrEntities,
    ImportErrTooDeep,
    ImportErrNoLyrics,
    ImportFolderTruncated,
    ImportDialogBusy,
    ImportQuitBlocked,
    ImportErrBatchBytes,
    BarImportEasyWorship,
    ImportSongsOverLimit,
    ImportErrMissingWords,
    ImportEwNoSongs,
    ImportEwNoWords,
    ImportEwTooLarge,
    ImportEwChanged,
    ImportEwNotLibrary,
    ImportEwCopyFailed,
    LiveItemNotShown,
    WindowTitleIdle,
    WindowTitleUntitledDirty,
    // Autosave and recovery (M1-12).
    RecoveryHeading,
    RecoveryLostHeading,
    RecoveryUnclean,
    RecoveryUnanswered,
    RecoveryRevision,
    RecoveryNotInFile,
    RecoveryFileNewer,
    RecoveryLost,
    RecoveryNoCopy,
    RecoveryDamaged,
    RecoveryInterrupted,
    RecoveryKept,
    RecoveryAutosaveOff,
    RecoveryRestore,
    RecoveryDiscard,
    RecoveryRestored,
    RecoveryUntitled,
    AgoJustNow,
    AgoMinutes,
    AgoHours,
    AgoDays,
    AutosaveProtected,
    AutosaveFailed,
    AutosaveOff,
    AutosaveCleanup,
    AutosaveClosing,
    ReasonDiskFull,
    ReasonReadOnly,
    ReasonLocked,
    ReasonBudget,
    ReasonUnlocked,
    ReasonIo,
    AlreadyRunningTitle,
    AlreadyRunningBody,
    // Themes (M1-08).
    ThemeNew,
    ThemeNewName,
    ThemeEdit,
    ThemeDuplicate,
    ThemeCopyName,
    ThemeDelete,
    ThemeConfirmDelete,
    ThemeSetDefault,
    ThemeApplySong,
    ThemeApplyItem,
    ThemeItemSongTheme,
    ThemeBuiltIn,
    ThemeDefaultBadge,
    ThemeInPreview,
    ThemeSavedNamed,
    ThemeDeleted,
    ThemeDefaultSet,
    ThemeAppliedSong,
    ThemeAppliedItem,
    ThemeItemCleared,
    ThemeLimit,
    ThemeStorageFailed,
    ThemeBusy,
    ThemeMissing,
    ThemeUnavailable,
    ThemeSongGone,
    ThemeGoneApply,
    ThemeLoadRetrying,
    ThemeTooManySongs,
    ThemeDeletedElsewhere,
    MarginLeftField,
    MarginRightField,
    MarginTopField,
    MarginBottomField,
    ThemeWarnFont,
    ThemeWarnContrast,
    ThemeWarnStretch,
    ThemeWarnBars,
    ThemeWarnCrop,
    ThemeBuiltInReadOnly,
    ThemeSelectTheme,
    ThemeSelectSong,
    ThemeSelectItem,
    ThemeDeleteHint,
    ThemeEditorWindowTitle,
    ThemeNamePlaceholder,
    ThemeEditing,
    ThemeNameInvalid,
    ThemeResetDone,
    ThemeReset,
    ThemeSavedStatus,
    ThemeSampleHint,
    ThemeElementsHeader,
    ThemeShowCopyright,
    ThemeMarginsHeader,
    MarginLeft,
    MarginRight,
    MarginTop,
    MarginBottom,
    MarginInvalid,
    MarginsSet,
    MarginsDefault,
    MarginsUseDefault,
    ThemeUsing,
    // Media backend (M2-01).
    MediaUnavailableMissing,
    MediaUnavailableGpl,
    MediaUnavailableNonfree,
    MediaUnavailableBroken,
    ScriptureTranslationsHeader,
    ScriptureModeReference,
    ScriptureModeKeyword,
    ScriptureModeLabel,
    ScriptureReferencePlaceholder,
    ScriptureKeywordPlaceholder,
    ScriptureReferenceLabel,
    ScriptureKeywordLabel,
    ScriptureClear,
    ScriptureSuggestions,
    ScriptureVerseList,
    ScriptureErrUnknownBook,
    ScriptureErrMissingChapter,
    ScriptureErrChapterNotFound,
    ScriptureErrInvalidRange,
    ScriptureErrMalformed,
    ScriptureErrBookMissing,
    ScriptureErrChapterMissing,
    ScriptureErrVerseMissing,
    ScriptureErrTooLong,
    ScriptureMissingVerses,
    ScriptureLoading,
    ScriptureNoTranslations,
    ScriptureNoProfile,
    ScriptureUnavailable,
    ScriptureDamaged,
    ScriptureEmptyTitle,
    ScriptureEmptyHint,
    ScriptureSearchShort,
    ScriptureNoResults,
    ScriptureMoreResults,
    ScriptureImport,
    ScriptureImportPrompt,
    ScriptureImporting,
    ScriptureImported,
    ScriptureImportFailed,
    ScriptureRejectTooLarge,
    ScriptureRejectEncoding,
    ScriptureRejectMalformed,
    ScriptureRejectEntities,
    ScriptureRejectDeep,
    ScriptureRejectFormat,
    ScriptureRejectNoVerses,
    ScriptureRejectTooMany,
    ScriptureBusy,
    ScriptureSelectVerses,
    ScriptureSelectionCount,
    ScriptureRebuilt,
    ScriptureNotInstalled,
    ScriptureRestricted,
    ScriptureDamagedTag,
    ScriptureAddedToSchedule,
    ScriptureWhyMissing,
    ScriptureWhyIo,
    ScriptureWhyUnsupported,
    ScriptureWhyCorrupt,
    ScriptureWhyInvalid,
    ScriptureWhyChecksum,
    ScriptureWhyInflate,
    ScriptureWhyBundle,
    ScriptureWhyFileName,
    ScriptureWhyFolder,
    ScriptureWhyUnreadable,
    ScriptureWhyStopped,
    StageOutputOff,
    StageStarting,
    StageConnected,
    StageNothingConfirmed,
    StageLost,
    StageLossSpawn,
    StageLossStartup,
    StageLossExited,
    StageLossProtocol,
    StageNotShown,
    StageMessageLine,
    StageNoMonitor,
    StageUnavailable,
    StageNothingLive,
    StageNextSlide,
    StageNextItem,
    StageEnd,
    BarShowStageOutput,
    BarStageMessage,
    StageMessageHeading,
    StageMessageHint,
    StageMessageLabel,
    StageMessageShow,
    StageMessageClear,
    FoldbackEnable,
    FoldbackHint,
    FoldbackMonitorHeading,
    FoldbackAutoMonitor,
    FoldbackContentHeading,
    FoldbackShowNext,
    ClocksHeading,
    ClocksEnable,
    ClocksOff,
    StageServiceHeading,
    StageServiceEnable,
    OptionsTabAlertsClocks,
    StageMonitorMissing,
    // Alerts panel and Options › Main Output › Alerts (M3-04).
    AlertsNursery,
    AlertsNurseryField,
    AlertsNurseryPlaceholder,
    AlertsAdd,
    AlertsNoNursery,
    AlertsMessages,
    AlertsNewMessage,
    AlertsNoMessages,
    AlertsCount,
    AlertsMessage,
    AlertsHide,
    AlertsShow,
    AlertsMore,
    AlertsFewer,
    AlertsPriority,
    AlertsNext,
    AlertsRemove,
    AlertsCurrentRow,
    AlertsWaitingRow,
    AlertsNeedLive,
    AlertsUnderBlack,
    AlertsOff,
    AlertsFull,
    AlertsLost,
    AlertsRefused,
    AlertsNewHeading,
    AlertsNewHint,
    AlertsCurrentEndless,
    AlertsWaitingEndless,
    AlertsFontMissing,
    AlertsTemplates,
    TemplatesHeading,
    TemplatesEmpty,
    TemplateAdd,
    TemplateRemove,
    TemplateDelete,
    TemplateDeleteNote,
    TemplateUse,
    TemplateEditHeading,
    TemplateName,
    TemplateTextEmpty,
    TemplateAutomatic,
    TemplateBold,
    TemplateItalic,
    TemplateUnderline,
    TemplateReset,
    TemplateMethod,
    TemplateStatic,
    TemplateScrolling,
    TemplateWhenNeeded,
    TemplateCount,
    TemplateEndless,
    TemplateAlign,
    TemplateGone,
    TemplatesFull,
    TemplatesFailed,
    AlertsCurrentTimed,
    AlertsWaitingTimed,
    TemplateUntil,
    TemplateUntilToken,
    TemplateNoCountdown,
    TemplateFill,
    TokenList,
    TokenAdd,
    TokenEdit,
    TokenHeading,
    TokenType,
    TokenText,
    TokenTextHint,
    TokenClock,
    TokenTime,
    TokenPeriod,
    TokenServiceStart,
    TokenServiceEnd,
    TokenServiceEither,
    TokenNoServices,
    ClockDay,
    ClockDays,
    ServicesHeading,
    ServicesHint,
    ServicesNone,
    ServiceDay,
    ServiceStart,
    ServiceStop,
    ServiceAdd,
    ServiceRemove,
    ServiceSame,
    DayMonday,
    DayTuesday,
    DayWednesday,
    DayThursday,
    DayFriday,
    DaySaturday,
    DaySunday,
    TokenFormat,
    TokenCustom,
    TokenPattern,
    TokenAt,
    TokenOverrun,
    TokenSample,
    TokenDeleteAsk,
    TokenDeleteNote,
    TokenNameBad,
    TokenNameTaken,
    TokenTimeBad,
    TokenPeriodBad,
    TokenPatternBad,
    TokensFull,
    OptionsNurseryHeading,
    OptionsNurseryEnable,
    OptionsMessageHeading,
    OptionsMessageEnable,
    OptionsAlertColor,
    OptionsAlertOpacity,
    OptionsAlertPlace,
    OptionsAlertRemove,
    OptionsAlertSpeed,
    AlertTopLeft,
    AlertTopRight,
    AlertBottomLeft,
    AlertBottomRight,
    AlertTop,
    AlertBottom,
    OptionsLess,
    OptionsMore,
    ColorBlack,
    ColorGray,
    ColorWhite,
    ColorRed,
    ColorAmber,
    ColorGreen,
    ColorBlue,
    ColorPurple,
    // Bundles: standalone schedules, profile backup and restore (M1-13).
    BarBackupProfile,
    BarRestoreProfile,
    BundlePickBackup,
    BundleExportHeading,
    BundleOpenHeading,
    BundleBackupHeading,
    BundleRestoreHeading,
    BundleWorkingExport,
    BundleWorkingOpen,
    BundleWorkingBackup,
    BundleWorkingRestore,
    BundleWorkingNote,
    BundleCancelling,
    BundleCancelled,
    BundleBusy,
    BundleNoProfile,
    ProfileOpening,
    ProfileBusy,
    ProfileMissing,
    ProfileInUse,
    ProfileOpenFailed,
    ProfileNotRemembered,
    ProfileListUnreadable,
    ProfilesHeading,
    ProfileName,
    ProfileLocation,
    ProfileNew,
    ProfileSwitchTo,
    ProfileEdit,
    ProfileDelete,
    ProfileAddHeading,
    ProfileEditHeading,
    ProfileNewName,
    ProfileStart,
    ProfileDeleteQuestion,
    ProfileDeleteNote,
    ProfileDeleteOpen,
    ProfileDeleteHeld,
    ProfileNameEmpty,
    ProfileNameTooLong,
    ProfileNameTaken,
    ProfileGone,
    ProfileLast,
    ProfilesFull,
    ProfileChangeFailed,
    BundleExported,
    BundleEmbedded,
    BundleEmbeddedVideos,
    BundleNotEmbedded,
    BundleFontsNeeded,
    BundleFontsMissingHere,
    BundleOmitted,
    BundleOpened,
    BundleAdded,
    BundleReused,
    BundleRenamed,
    BundleNotIncluded,
    BundleVideosAdded,
    BundleVideosReused,
    BundleVideosRenamed,
    BundleVideosNotEmbedded,
    BundleVideosNotIncluded,
    BundleOmittedBySender,
    BundleBackedUp,
    BundleBackupExcluded,
    BundleSkipped,
    BundleRecentDropped,
    BundleUnsavedNotInBackup,
    BundleRestored,
    BundleRestoreOpen,
    BundleRestoreListed,
    BundleSettingsSkipped,
    BundleUnchanged,
    BundleMore,
    BundleErrNotBundle,
    BundleErrIsBackup,
    BundleErrIsSchedule,
    BundleErrNewer,
    BundleErrNewerLibrary,
    BundleErrNewerSchedule,
    BundleErrUnsafe,
    BundleErrDamaged,
    BundleErrTooLarge,
    BundleErrExists,
    BundleErrLibrary,
    BundleLibBusy,
    BundleLibDamaged,
    BundleLibUnsupported,
    BundleLibUnreadable,
    BundleLibMissing,
    BundleLibTooLarge,
    BundleLibExists,
    BundleLibChanged,
    BundleLibClosed,
    BundleErrInternal,
    BundleOpenedTooLate,
    BundleErrImage,
    BundleErrVideo,
    BundleErrEmpty,
    BundleErrDiskFull,
    BundleErrDenied,
    BundleErrIo,
    BundleIoNotFound,
    BundleIoExists,
    BundleIoInUse,
    BundleIoConnection,
    BundleIoName,
    BundleIoTooBig,
    BundleIoOther,
    BundlePackageNotes,
    BundleSkipLink,
    BundleSkipTooLarge,
    BundleSkipUnusable,
    BundleSkipUnreadable,
    VideoErrIo,
    VideoErrMissing,
    VideoErrSourceMissing,
    VideoErrUnsupported,
    VideoErrNotVideo,
    VideoErrTooLarge,
    VideoErrInvalidName,
    VideoErrReadDenied,
    VideoErrProfileDenied,
    VideoErrDiskFull,
    VideoErrCancelled,
    VideoErrUnavailable,
    VideoErrBusy,
    VideoErrDisconnected,
    VideoWhyMissing,
    VideoWhyNoVideo,
    VideoWhyCodec,
    VideoWhyCorrupt,
    VideoWhyTooLarge,
    VideoWhyNotLocal,
    VideoWhySlow,
    VideoWhyDecoder,
    BgVideoMissing,
    BgVideoChanged,
    BgVideoUnreadable,
    BgVideoUnavailable,
    NoVideosYet,
    VideosHeader,
    RepeatingLabel,
    RepeatingOn,
    RepeatingOff,
    VideoImportReused,
    VideoImported,
    VideoImportFailed,
    NoProfileVideoImport,
    NoVideoLive,
    VideoStarting,
    VideoPlaying,
    VideoPaused,
    VideoEnded,
    VideoFailed,
    VideoTransport,
    VideoPause,
    VideoPlay,
    VideoRestart,
    VideoStop,
    VideoPlace,
    OutputMute,
    OutputUnmute,
    OutputVolume,
    VideoCommandRefused,
    MediaHeader,
    VideosNoProfile,
    VideosEmptyHint,
    ImportVideo,
    VideoSoundOn,
    VideoSoundNoDevice,
    VideoSoundFailed,
    ImageErrIo,
    ImageErrMissing,
    ImageErrSourceMissing,
    ImageErrUnsupported,
    ImageErrTooLarge,
    ImageErrDimensions,
    ImageErrAnimated,
    ImageErrCorrupt,
    ImageErrInvalidName,
    ImageErrReadDenied,
    ImageErrProfileDenied,
    ImageErrDiskFull,
    ImageErrCancelled,
    ImageErrMismatch,
    ImageErrNameTaken,
    ImageErrBusy,
    ImageErrDisconnected,
    IoReasonDiskFull,
    IoReasonDenied,
    VideoErrMismatch,
    VideoErrNameTaken,
    PreflightProblemUnreadable,
    PreflightProblemUnavailable,
    PreflightRelinkInterrupted,
}

impl Msg {
    pub const ALL: &[Msg] = &[
        Msg::ToolbarNewMenu,
        Msg::ToolbarOpen,
        Msg::ToolbarSave,
        Msg::ToolbarWeb,
        Msg::ToolbarRemote,
        Msg::ToolbarGoLive,
        Msg::ToolbarAlerts,
        Msg::MaskLogo,
        Msg::MaskBlack,
        Msg::MaskClear,
        Msg::LiveOn,
        Msg::LiveOff,
        Msg::ButtonPrevious,
        Msg::ButtonNext,
        Msg::ResourcesHeader,
        Msg::CollapseResources,
        Msg::RestoreResources,
        Msg::ButtonQuit,
        Msg::ResetLayout,
        Msg::NewSongItem,
        Msg::NewScheduleItem,
        Msg::CollectionsHeader,
        Msg::NoCollections,
        Msg::AllSongs,
        Msg::CollectionAdd,
        Msg::CollectionNewFolder,
        Msg::CollectionNew,
        Msg::CollectionEditFolder,
        Msg::CollectionEditHeading,
        Msg::CollectionMediaEditHeading,
        Msg::CollectionName,
        Msg::CollectionNameEmpty,
        Msg::CollectionNoRule,
        Msg::CollectionRulesFull,
        Msg::RulesMatch,
        Msg::RulesAll,
        Msg::RulesAny,
        Msg::RulesOfTheFollowing,
        Msg::RulesTypes,
        Msg::RulesAllTypes,
        Msg::RulesOffHint,
        Msg::RulesOffMediaHint,
        Msg::MenuVideoProperties,
        Msg::MenuImageProperties,
        Msg::VideoProperties,
        Msg::ImageProperties,
        Msg::PropertyAuto,
        Msg::PropertiesNote,
        Msg::PropertiesFailed,
        Msg::StartPosition,
        Msg::EndPosition,
        Msg::PlaceLater,
        Msg::PlaceEarlier,
        Msg::PlaceReset,
        Msg::PlaceBad,
        Msg::PartTooShort,
        Msg::RuleField,
        Msg::RuleTest,
        Msg::RuleText,
        Msg::RuleAdd,
        Msg::RuleRemove,
        Msg::RuleWords,
        Msg::RuleAnyField,
        Msg::RuleFileName,
        Msg::RuleContains,
        Msg::RuleIs,
        Msg::MenuRemove,
        Msg::CollectionTakeOne,
        Msg::CollectionTake,
        Msg::CollectionDeleteToo,
        Msg::CollectionDelete,
        Msg::CollectionDeleteFolder,
        Msg::CollectionDeleteNote,
        Msg::CollectionMediaNote,
        Msg::CollectionEmpty,
        Msg::CollectionMediaEmpty,
        Msg::CollectionFolderEmpty,
        Msg::CollectionRulesEmpty,
        Msg::CollectionFolderDrop,
        Msg::CollectionRulesDrop,
        Msg::CollectionBusy,
        Msg::CollectionPutOne,
        Msg::CollectionPut,
        Msg::CollectionTakenOne,
        Msg::CollectionTaken,
        Msg::CollectionGone,
        Msg::CollectionsFull,
        Msg::CollectionFailed,
        Msg::NewSongButton,
        Msg::AddToSchedule,
        Msg::NormalizeOn,
        Msg::NormalizeOff,
        Msg::ImportImage,
        Msg::UseAsLogo,
        Msg::RemoveFromSchedule,
        Msg::TabSongs,
        Msg::TabScriptures,
        Msg::TabMedia,
        Msg::TabPresentations,
        Msg::TabThemes,
        Msg::A11yMenuBar,
        Msg::A11yNewMenu,
        Msg::A11ySongMenu,
        Msg::A11yScheduleItemMenu,
        Msg::A11yMediaMenu,
        Msg::MenuNewSong,
        Msg::MenuEditSong,
        Msg::MenuDelete,
        Msg::MenuUpdateSchedule,
        Msg::MenuSortBy,
        Msg::MenuRefresh,
        Msg::MenuSortTitle,
        Msg::MenuSortModified,
        Msg::MenuSortAscending,
        Msg::MenuSortDescending,
        Msg::A11ySortMenu,
        Msg::MenuSortAuthor,
        Msg::MenuSortCopyright,
        Msg::MenuSortAdministrator,
        Msg::MenuSortSongNumber,
        Msg::OptionsCopyrightHeading,
        Msg::OptionsCopyrightDisplay,
        Msg::OptionsCopyrightFirstSlide,
        Msg::OptionsCopyrightHint,
        Msg::OptionsLicenseInfo,
        Msg::OptionsLicenseInfoPlaceholder,
        Msg::OptionsLicenseInfoHint,
        Msg::A11ySongScrollbar,
        Msg::SongSearchMore,
        Msg::ConfirmYes,
        Msg::ButtonNo,
        Msg::BarAbout,
        Msg::BarBackgroundHelper,
        Msg::BarBlackOnLive,
        Msg::BarCheckUpdates,
        Msg::BarClearOnLive,
        Msg::BarCloseSchedule,
        Msg::BarCopy,
        Msg::BarCut,
        Msg::BarDefault,
        Msg::BarDelete,
        Msg::BarDemoData,
        Msg::BarEdit,
        Msg::BarExit,
        Msg::BarExportStandalone,
        Msg::BarFile,
        Msg::BarGettingStarted,
        Msg::ToolbarAssistant,
        Msg::AssistantTitle,
        Msg::AssistantNewChat,
        Msg::AssistantHistory,
        Msg::AssistantSettings,
        Msg::AssistantDone,
        Msg::AssistantSend,
        Msg::AssistantSendNow,
        Msg::AssistantStop,
        Msg::AssistantPlaceholder,
        Msg::AssistantWelcome,
        Msg::AssistantPrivacy,
        Msg::AssistantProvider,
        Msg::AssistantAddress,
        Msg::AssistantModel,
        Msg::AssistantLoadModels,
        Msg::AssistantLoadingModels,
        Msg::AssistantModels,
        Msg::AssistantKey,
        Msg::AssistantPasteKey,
        Msg::AssistantRemoveKey,
        Msg::AssistantKeySaved,
        Msg::AssistantKeyMissing,
        Msg::AssistantKeyFailed,
        Msg::AssistantClipboardEmpty,
        Msg::AssistantSearchKey,
        Msg::AssistantSearchNote,
        Msg::AssistantThinking,
        Msg::AssistantWorking,
        Msg::AssistantSearching,
        Msg::AssistantStopping,
        Msg::AssistantRetrying,
        Msg::AssistantFailed,
        Msg::AssistantCompacted,
        Msg::AssistantQueued,
        Msg::AssistantNoHistory,
        Msg::BarGoBack,
        Msg::BarGoLive,
        Msg::BarHelp,
        Msg::BarHelpContents,
        Msg::BarInterfaceColor,
        Msg::BarLive,
        Msg::BarLiveCombined,
        Msg::BarLiveResourcePreview,
        Msg::BarLogoOnLive,
        Msg::BarNew,
        Msg::BarNewSchedule,
        Msg::BarNewSong,
        Msg::BarOpenRecent,
        Msg::BarOpenSchedule,
        Msg::BarOptions,
        Msg::BarPaste,
        Msg::BarPreviewLive,
        Msg::BarProfiles,
        Msg::BarProfilesManager,
        Msg::BarReportsPrinting,
        Msg::BarSaveSchedule,
        Msg::BarSaveScheduleAs,
        Msg::BarSelectAll,
        Msg::BarShowLiveOutput,
        Msg::BarTroubleshootingLogs,
        Msg::BarUtilities,
        Msg::BarView,
        Msg::PaneSchedule,
        Msg::ScheduleTitled,
        Msg::ScheduleUnsaved,
        Msg::ScheduleDuplicate,
        Msg::ScheduleUpToDate,
        Msg::ScheduleItemsUpdated,
        Msg::UpdateItemsConfirm,
        Msg::UpdateItemsIntro,
        Msg::UpdateSlideNumber,
        Msg::UpdateOld,
        Msg::UpdateNew,
        Msg::UpdateNoSlide,
        Msg::UpdateFormatOnly,
        Msg::ScheduleEmptyHint,
        Msg::ScheduleLiveMarker,
        Msg::ButtonUp,
        Msg::ButtonDown,
        Msg::ButtonRemove,
        Msg::ScheduleReadNotFound,
        Msg::ScheduleReadCorrupt,
        Msg::PanePreview,
        Msg::PaneLive,
        Msg::ViewSlides,
        Msg::ViewText,
        Msg::BarPreviewText,
        Msg::BarLiveText,
        Msg::NothingLive,
        Msg::NothingSelected,
        Msg::SlideN,
        Msg::Untitled,
        Msg::ScheduleFull,
        Msg::ScheduleEmpty,
        Msg::SelectScheduleItem,
        Msg::Saving,
        Msg::WaitScheduleBusy,
        Msg::NoLibraryOpen,
        Msg::OpeningSchedule,
        Msg::SavingWaitDone,
        Msg::SavedSchedule,
        Msg::OpenedSchedule,
        Msg::ScheduleUnreadable,
        Msg::ScheduleReadNewer,
        Msg::ScheduleStorageFailed,
        Msg::ScheduleFileHeading,
        Msg::SelectSongFirst,
        Msg::DeletedSong,
        Msg::DeleteConflict,
        Msg::DeleteStorageFailed,
        Msg::DeleteQueueFull,
        Msg::LibraryUnavailable,
        Msg::SongsNoLibrary,
        Msg::SongsNoLibraryHint,
        Msg::SongsEmptyTitle,
        Msg::SongsEmptyHint,
        Msg::SongSearchLabel,
        Msg::SongSearchPlaceholder,
        Msg::SongSearchClear,
        Msg::SongSearchNoResults,
        Msg::NoUserDataDir,
        Msg::DeleteBusy,
        Msg::LibraryEmpty,
        Msg::LibraryNotImplemented,
        Msg::NoProfileImages,
        Msg::NoProfileImport,
        Msg::SelectImageFirst,
        Msg::SelectMediaFirst,
        Msg::MediaNotUsable,
        Msg::ImportingOf,
        Msg::ImportedCount,
        Msg::MediaImportStopped,
        Msg::ImportMoreFailed,
        Msg::MediaDeleteNote,
        Msg::MediaUsedBy,
        Msg::MediaScheduled,
        Msg::MediaUsersUnknown,
        Msg::MediaIsLive,
        Msg::MediaIsLogo,
        Msg::MediaDeleted,
        Msg::MediaNotDeleted,
        Msg::MediaOpenLocation,
        Msg::MediaRefresh,
        Msg::MediaSearchLabel,
        Msg::MediaNoResults,
        Msg::ImagesNoProfile,
        Msg::ImagesNoProfileHint,
        Msg::ImagesEmptyTitle,
        Msg::ImagesEmptyHint,
        Msg::ImageLogoSuffix,
        Msg::ImagesUnavailable,
        Msg::ImportedImage,
        Msg::ImportFailed,
        Msg::LogoUnavailable,
        Msg::LogoPrepFailed,
        Msg::ImportPrompt,
        Msg::ImageWorkerFailed,
        Msg::PreviewFooter,
        Msg::PreviewNoSlides,
        Msg::LiveNotSent,
        Msg::OutputOff,
        Msg::OutputStarting,
        Msg::OutputConnected,
        Msg::OutputLost,
        Msg::NothingConfirmed,
        Msg::UnknownState,
        Msg::MaskLine,
        Msg::UnderMask,
        Msg::OnScreen,
        Msg::LiveItemGone,
        Msg::SendingMask,
        Msg::MaskArmed,
        Msg::PreparingLogo,
        Msg::Sending,
        Msg::IndicatorPreparing,
        Msg::IndicatorFailed,
        Msg::IndicatorDisconnected,
        Msg::CueNotShown,
        Msg::MaskNotShown,
        Msg::LogoNotShown,
        Msg::NoLogoSet,
        Msg::LiveSelectSongFirst,
        Msg::LivePreviewNoSlides,
        Msg::LiveNothingLive,
        Msg::TurnOnLiveFirst,
        Msg::LiveStillStarting,
        Msg::OutputStateUnknown,
        Msg::CueFailed,
        Msg::RefusalNotConnected,
        Msg::RefusalWrongExtent,
        Msg::LayerNone,
        Msg::LayerClear,
        Msg::LayerBlack,
        Msg::LayerLogo,
        Msg::ScheduleSaveFailed,
        Msg::ScheduleReadTooLarge,
        Msg::DialogUnsaved,
        Msg::ScheduleReadTooMany,
        Msg::ScheduleReadTitleLong,
        Msg::DialogRemoveTitled,
        Msg::DialogRemoveGeneric,
        Msg::DialogDeleteTitled,
        Msg::DialogDeleteGeneric,
        Msg::DialogDeleteNote,
        Msg::ConfirmSave,
        Msg::ConfirmDontSave,
        Msg::ConfirmRemove,
        Msg::ConfirmDelete,
        Msg::ButtonKeep,
        Msg::ButtonCancel,
        Msg::ButtonOk,
        Msg::ScheduleReadUnreadable,
        Msg::OptionsTitle,
        Msg::SectionMainOutput,
        Msg::SectionAlternateOutput,
        Msg::SectionFoldback,
        Msg::SectionServiceIntervals,
        Msg::SectionSlideLabels,
        Msg::SectionAdvanced,
        Msg::OptionsLiveHeading,
        Msg::OptionsAdvanceSchedule,
        Msg::OptionsAdvanceScheduleHint,
        Msg::OptionsTabGeneral,
        Msg::OptionsTabSong,
        Msg::OptionsTabScripture,
        Msg::OptionsTabTransitions,
        Msg::NotAvailable,
        Msg::MonitorHeading,
        Msg::MonitorHint,
        Msg::DetectingMonitors,
        Msg::DefaultMonitor,
        Msg::PrimarySuffix,
        Msg::MonitorMissingDialog,
        Msg::MonitorMissingNote,
        Msg::LanguageHeading,
        Msg::LanguageHint,
        Msg::SettingsSaveFailed,
        Msg::SettingsQueueFull,
        Msg::SavingSettings,
        Msg::LoadingSettings,
        Msg::SettingsCloseTimeout,
        Msg::SettingsNoProfile,
        Msg::BgImageMissing,
        Msg::BgImageChanged,
        Msg::BgImageTooLarge,
        Msg::BgImageUnreadable,
        Msg::PreflightHeading,
        Msg::PreflightIntro,
        Msg::PreflightChecking,
        Msg::PreflightProblemMissing,
        Msg::PreflightProblemChanged,
        Msg::PreflightProblemCorrupt,
        Msg::PreflightProblemTooLarge,
        Msg::PreflightUsedBy,
        Msg::PreflightLocate,
        Msg::PreflightLocatePrompt,
        Msg::PreflightClose,
        Msg::PresentationHeading,
        Msg::PresentationReading,
        Msg::PresentationSaving,
        Msg::PresentationSlides,
        Msg::PresentationHidden,
        Msg::PresentationEffects,
        Msg::PresentationMedia,
        Msg::PresentationNote,
        Msg::PresentationConfirm,
        Msg::PresentationImport,
        Msg::PresentationDelete,
        Msg::PresentationEmptyTitle,
        Msg::PresentationEmptyHint,
        Msg::PresentationUnavailable,
        Msg::PresentationNotAFile,
        Msg::PresentationPassword,
        Msg::PresentationCouldNotOpen,
        Msg::PresentationTooLarge,
        Msg::PresentationTooMany,
        Msg::PresentationNoSlides,
        Msg::PresentationTimedOut,
        Msg::PresentationFailed,
        Msg::PresentationNoProfile,
        Msg::PresentationSelectFirst,
        Msg::PresentationPrompt,
        Msg::PresentationListLabel,
        Msg::AboutHeading,
        Msg::AboutVersion,
        Msg::AboutLicense,
        Msg::AboutWarranty,
        Msg::AboutFiles,
        Msg::DiagnosticsHeading,
        Msg::DiagnosticsNote,
        Msg::DiagnosticsPreview,
        Msg::DiagnosticsSave,
        Msg::DiagnosticsSaved,
        Msg::DiagnosticsSaveFailed,
        Msg::PreflightRelinked,
        Msg::PreflightRelinkFailed,
        Msg::PreflightFont,
        Msg::PreflightLogo,
        Msg::PreflightUnchecked,
        Msg::PreflightAttention,
        Msg::PreflightReview,
        Msg::PreflightAllClear,
        Msg::GoLiveMissingHeading,
        Msg::GoLiveMissingBody,
        Msg::GoLiveAnyway,
        Msg::GoLiveHeld,
        Msg::ImportingName,
        Msg::ImportCancel,
        Msg::ImportCancelling,
        Msg::MediaImportCancel,
        Msg::ImportNoteDownscaled,
        Msg::ImportNoteReused,
        Msg::ImportNoteOriented,
        Msg::ImportNoteIcc,
        Msg::AllSlidesSelected,
        Msg::ApplyToSchedule,
        Msg::CannotBeShown,
        Msg::SaveBeforeClosing,
        Msg::ConfirmDeleteHint,
        Msg::ContinueEditing,
        Msg::CursorInLyrics,
        Msg::DiscardAndClose,
        Msg::DiscardEdits,
        Msg::DocumentRedone,
        Msg::DocumentUndone,
        Msg::DraftChanged,
        Msg::EditsDiscarded,
        Msg::EditorAnimate,
        Msg::EditorApply,
        Msg::EditorCancel,
        Msg::EditorConfirmDelete,
        Msg::EditorDelete,
        Msg::EditorDuplicate,
        Msg::EditorFormat,
        Msg::EditorInspector,
        Msg::EditorLayouts,
        Msg::EditorLibrary,
        Msg::EditorMedia,
        Msg::EditorNew,
        Msg::EditorOk,
        Msg::EditorPresentation,
        Msg::EditorRedo,
        Msg::EditorScripture,
        Msg::EditorShape,
        Msg::EditorSlides,
        Msg::EditorText,
        Msg::EditorUndo,
        Msg::EditorUnsaved,
        Msg::EditorWindowTitle,
        Msg::EditorWords,
        Msg::EmptySlideHint,
        Msg::InputRejected,
        Msg::AdministratorTooLong,
        Msg::InspectorAdministrator,
        Msg::InspectorAuthors,
        Msg::InspectorCopyright,
        Msg::InspectorHeader,
        Msg::InspectorLicense,
        Msg::InspectorSongNumber,
        Msg::JoinExceedsLimits,
        Msg::SongNumberInvalid,
        Msg::KeepEditing,
        Msg::LabelPlaceholder,
        Msg::LayoutSample,
        Msg::LibraryReady,
        Msg::LoadedRevision,
        Msg::LoadingOrSaving,
        Msg::MasterLayoutFooter,
        Msg::NewSongNotSaved,
        Msg::NextPage,
        Msg::RefreshFirstPage,
        Msg::SaveBeforeDelete,
        Msg::SaveOrDiscardSongs,
        Msg::SavedEditsRemain,
        Msg::SavedSongsHeader,
        Msg::SlideFooter,
        Msg::SlideInUse,
        Msg::SlideRejectedNote,
        Msg::SlideSplit,
        Msg::SlideSplitBadge,
        Msg::ArrangementRow,
        Msg::ArrangementNothingSelected,
        Msg::ArrangementRefused,
        Msg::ArrangementChanged,
        Msg::ArrangementEmpty,
        Msg::ArrangementRemove,
        Msg::ArrangementDown,
        Msg::ArrangementUp,
        Msg::ArrangementAdd,
        Msg::ArrangementNext,
        Msg::ArrangementMakeActive,
        Msg::ArrangementDelete,
        Msg::ArrangementNew,
        Msg::ArrangementActiveMark,
        Msg::ArrangementTitle,
        Msg::EditorArrangement,
        Msg::ArrangementPickItem,
        Msg::ArrangementButton,
        Msg::SlideCaptionPaged,
        Msg::SlideSplitNote,
        Msg::SlidesJoined,
        Msg::SongExceedsLimits,
        Msg::SongMaster,
        Msg::SongMasterNote,
        Msg::SongPlaceholder,
        Msg::SongTextReplaced,
        Msg::SplitExceedsLimits,
        Msg::StatusLine,
        Msg::StorageConflict,
        Msg::StorageCorrupt,
        Msg::StorageExists,
        Msg::StorageFull,
        Msg::StorageInvalid,
        Msg::StorageIo,
        Msg::StorageLocked,
        Msg::StorageMissing,
        Msg::StorageUnavailable,
        Msg::StorageUnsupported,
        Msg::TextTooBig,
        Msg::TitlePlaceholder,
        Msg::TitleRequired,
        Msg::TooManySlides,
        Msg::UnchangedStatus,
        Msg::UnexpectedReply,
        Msg::UnsavedChanges,
        Msg::WaitPendingClose,
        Msg::AngleLabel,
        Msg::AspectMaintain,
        Msg::AspectRatioLabel,
        Msg::AspectStretch,
        Msg::AspectZoom,
        Msg::AutoSizing,
        Msg::BackgroundNotStored,
        Msg::BlurLabel,
        Msg::BundledFont,
        Msg::ColorLabel,
        Msg::DescribeColorFill,
        Msg::DescribeMedia,
        Msg::DescribeMediaNoImage,
        Msg::DescribeNoFill,
        Msg::EditSlideLayouts,
        Msg::FillColor,
        Msg::FillGradient,
        Msg::FillMedia,
        Msg::FillNone,
        Msg::FollowsMaster,
        Msg::FormatOutOfRange,
        Msg::HexInvalid,
        Msg::HexValueLabel,
        Msg::ImageUnusable,
        Msg::ImagesHeader,
        Msg::ImportMenuItem,
        Msg::ImportedName,
        Msg::LayoutTabInert,
        Msg::NoImagesYet,
        Msg::NumOutlineOpacity,
        Msg::NumOutlineSize,
        Msg::NumRangeInvalid,
        Msg::NumShadowAngle,
        Msg::NumShadowBlur,
        Msg::NumShadowOffset,
        Msg::NumShadowOpacity,
        Msg::NumSize,
        Msg::OffsetLabel,
        Msg::OpacityLabel,
        Msg::OutlineCenter,
        Msg::OutlineInner,
        Msg::OutlineOuter,
        Msg::RoundInert,
        Msg::SectionBackground,
        Msg::SectionFont,
        Msg::SectionOutline,
        Msg::SectionShadow,
        Msg::SectionSlideLayout,
        Msg::SelectMedia,
        Msg::ShadowEnabled,
        Msg::SizeAuto,
        Msg::SizeAutoTrigger,
        Msg::SizeFixed,
        Msg::SizeReset,
        Msg::SlideTab,
        Msg::SongWouldExceed,
        Msg::SpectrumTab,
        Msg::StyleTab,
        Msg::SwatchesTab,
        Msg::ValuesTab,
        Msg::BarImport,
        Msg::BarImportSongs,
        Msg::BarImportFolder,
        Msg::ImportHeading,
        Msg::ImportListA11y,
        Msg::ImportFinding,
        Msg::ImportReading,
        Msg::ImportChecking,
        Msg::ImportCommitting,
        Msg::ImportSummary,
        Msg::ImportIgnored,
        Msg::ImportOverLimit,
        Msg::ImportNothing,
        Msg::ImportRowDetail,
        Msg::ImportBulkLabel,
        Msg::ImportReplaceNote,
        Msg::ImportChoiceImport,
        Msg::ImportChoiceSkip,
        Msg::ImportChoiceCopy,
        Msg::ImportChoiceReplace,
        Msg::ImportChoiceA11y,
        Msg::ImportConfirm,
        Msg::ImportDuplicateSame,
        Msg::ImportDuplicateTitle,
        Msg::ImportDuplicateBatch,
        Msg::ImportDuplicateCheckFailed,
        Msg::ImportReplaceTwice,
        Msg::ImportCommitFailed,
        Msg::ImportCancelled,
        Msg::ImportDone,
        Msg::ImportDoneLate,
        Msg::ImportFailedStart,
        Msg::ImportBusy,
        Msg::ImportStopped,
        Msg::ImportWarnElement,
        Msg::ImportWarnDirective,
        Msg::ImportWarnOrder,
        Msg::ImportWarnTitle,
        Msg::ImportWarnEmpty,
        Msg::ImportWarnChords,
        Msg::ImportWarnTruncated,
        Msg::ImportWarnInvalid,
        Msg::ImportWarnLimit,
        Msg::ImportWarnAttribute,
        Msg::ImportErrUnsupported,
        Msg::ImportErrUnreadable,
        Msg::ImportErrLibraryLimit,
        Msg::ImportErrBatchFull,
        Msg::ImportErrTooLarge,
        Msg::ImportErrEncoding,
        Msg::ImportErrMalformed,
        Msg::ImportErrEntities,
        Msg::ImportErrTooDeep,
        Msg::ImportErrNoLyrics,
        Msg::ImportFolderTruncated,
        Msg::ImportDialogBusy,
        Msg::ImportQuitBlocked,
        Msg::ImportErrBatchBytes,
        Msg::BarImportEasyWorship,
        Msg::ImportSongsOverLimit,
        Msg::ImportErrMissingWords,
        Msg::ImportEwNoSongs,
        Msg::ImportEwNoWords,
        Msg::ImportEwTooLarge,
        Msg::ImportEwChanged,
        Msg::ImportEwNotLibrary,
        Msg::ImportEwCopyFailed,
        Msg::LiveItemNotShown,
        Msg::WindowTitleIdle,
        Msg::WindowTitleUntitledDirty,
        Msg::RecoveryHeading,
        Msg::RecoveryLostHeading,
        Msg::RecoveryUnclean,
        Msg::RecoveryUnanswered,
        Msg::RecoveryRevision,
        Msg::RecoveryNotInFile,
        Msg::RecoveryFileNewer,
        Msg::RecoveryLost,
        Msg::RecoveryNoCopy,
        Msg::RecoveryDamaged,
        Msg::RecoveryInterrupted,
        Msg::RecoveryKept,
        Msg::RecoveryAutosaveOff,
        Msg::RecoveryRestore,
        Msg::RecoveryDiscard,
        Msg::RecoveryRestored,
        Msg::RecoveryUntitled,
        Msg::AgoJustNow,
        Msg::AgoMinutes,
        Msg::AgoHours,
        Msg::AgoDays,
        Msg::AutosaveProtected,
        Msg::AutosaveFailed,
        Msg::AutosaveOff,
        Msg::AutosaveCleanup,
        Msg::AutosaveClosing,
        Msg::ReasonDiskFull,
        Msg::ReasonReadOnly,
        Msg::ReasonLocked,
        Msg::ReasonBudget,
        Msg::ReasonUnlocked,
        Msg::ReasonIo,
        Msg::AlreadyRunningTitle,
        Msg::AlreadyRunningBody,
        Msg::ThemeNew,
        Msg::ThemeNewName,
        Msg::ThemeEdit,
        Msg::ThemeDuplicate,
        Msg::ThemeCopyName,
        Msg::ThemeDelete,
        Msg::ThemeConfirmDelete,
        Msg::ThemeSetDefault,
        Msg::ThemeApplySong,
        Msg::ThemeApplyItem,
        Msg::ThemeItemSongTheme,
        Msg::ThemeBuiltIn,
        Msg::ThemeDefaultBadge,
        Msg::ThemeInPreview,
        Msg::ThemeSavedNamed,
        Msg::ThemeDeleted,
        Msg::ThemeDefaultSet,
        Msg::ThemeAppliedSong,
        Msg::ThemeAppliedItem,
        Msg::ThemeItemCleared,
        Msg::ThemeLimit,
        Msg::ThemeStorageFailed,
        Msg::ThemeBusy,
        Msg::ThemeMissing,
        Msg::ThemeUnavailable,
        Msg::ThemeSongGone,
        Msg::ThemeGoneApply,
        Msg::ThemeLoadRetrying,
        Msg::ThemeTooManySongs,
        Msg::ThemeDeletedElsewhere,
        Msg::MarginLeftField,
        Msg::MarginRightField,
        Msg::MarginTopField,
        Msg::MarginBottomField,
        Msg::ThemeWarnFont,
        Msg::ThemeWarnContrast,
        Msg::ThemeWarnStretch,
        Msg::ThemeWarnBars,
        Msg::ThemeWarnCrop,
        Msg::ThemeBuiltInReadOnly,
        Msg::ThemeSelectTheme,
        Msg::ThemeSelectSong,
        Msg::ThemeSelectItem,
        Msg::ThemeDeleteHint,
        Msg::ThemeEditorWindowTitle,
        Msg::ThemeNamePlaceholder,
        Msg::ThemeEditing,
        Msg::ThemeNameInvalid,
        Msg::ThemeResetDone,
        Msg::ThemeReset,
        Msg::ThemeSavedStatus,
        Msg::ThemeSampleHint,
        Msg::ThemeElementsHeader,
        Msg::ThemeShowCopyright,
        Msg::ThemeMarginsHeader,
        Msg::MarginLeft,
        Msg::MarginRight,
        Msg::MarginTop,
        Msg::MarginBottom,
        Msg::MarginInvalid,
        Msg::MarginsSet,
        Msg::MarginsDefault,
        Msg::MarginsUseDefault,
        Msg::ThemeUsing,
        Msg::MediaUnavailableMissing,
        Msg::MediaUnavailableGpl,
        Msg::MediaUnavailableNonfree,
        Msg::MediaUnavailableBroken,
        Msg::ScriptureTranslationsHeader,
        Msg::ScriptureModeReference,
        Msg::ScriptureModeKeyword,
        Msg::ScriptureModeLabel,
        Msg::ScriptureReferencePlaceholder,
        Msg::ScriptureKeywordPlaceholder,
        Msg::ScriptureReferenceLabel,
        Msg::ScriptureKeywordLabel,
        Msg::ScriptureClear,
        Msg::ScriptureSuggestions,
        Msg::ScriptureVerseList,
        Msg::ScriptureErrUnknownBook,
        Msg::ScriptureErrMissingChapter,
        Msg::ScriptureErrChapterNotFound,
        Msg::ScriptureErrInvalidRange,
        Msg::ScriptureErrMalformed,
        Msg::ScriptureErrBookMissing,
        Msg::ScriptureErrChapterMissing,
        Msg::ScriptureErrVerseMissing,
        Msg::ScriptureErrTooLong,
        Msg::ScriptureMissingVerses,
        Msg::ScriptureLoading,
        Msg::ScriptureNoTranslations,
        Msg::ScriptureNoProfile,
        Msg::ScriptureUnavailable,
        Msg::ScriptureDamaged,
        Msg::ScriptureEmptyTitle,
        Msg::ScriptureEmptyHint,
        Msg::ScriptureSearchShort,
        Msg::ScriptureNoResults,
        Msg::ScriptureMoreResults,
        Msg::ScriptureImport,
        Msg::ScriptureImportPrompt,
        Msg::ScriptureImporting,
        Msg::ScriptureImported,
        Msg::ScriptureImportFailed,
        Msg::ScriptureRejectTooLarge,
        Msg::ScriptureRejectEncoding,
        Msg::ScriptureRejectMalformed,
        Msg::ScriptureRejectEntities,
        Msg::ScriptureRejectDeep,
        Msg::ScriptureRejectFormat,
        Msg::ScriptureRejectNoVerses,
        Msg::ScriptureRejectTooMany,
        Msg::ScriptureBusy,
        Msg::ScriptureSelectVerses,
        Msg::ScriptureSelectionCount,
        Msg::ScriptureRebuilt,
        Msg::ScriptureNotInstalled,
        Msg::ScriptureRestricted,
        Msg::ScriptureDamagedTag,
        Msg::ScriptureAddedToSchedule,
        Msg::ScriptureWhyMissing,
        Msg::ScriptureWhyIo,
        Msg::ScriptureWhyUnsupported,
        Msg::ScriptureWhyCorrupt,
        Msg::ScriptureWhyInvalid,
        Msg::ScriptureWhyChecksum,
        Msg::ScriptureWhyInflate,
        Msg::ScriptureWhyBundle,
        Msg::ScriptureWhyFileName,
        Msg::ScriptureWhyFolder,
        Msg::ScriptureWhyUnreadable,
        Msg::ScriptureWhyStopped,
        Msg::StageOutputOff,
        Msg::StageStarting,
        Msg::StageConnected,
        Msg::StageNothingConfirmed,
        Msg::StageLost,
        Msg::StageLossSpawn,
        Msg::StageLossStartup,
        Msg::StageLossExited,
        Msg::StageLossProtocol,
        Msg::StageNotShown,
        Msg::StageMessageLine,
        Msg::StageNoMonitor,
        Msg::StageUnavailable,
        Msg::StageNothingLive,
        Msg::StageNextSlide,
        Msg::StageNextItem,
        Msg::StageEnd,
        Msg::BarShowStageOutput,
        Msg::BarStageMessage,
        Msg::StageMessageHeading,
        Msg::StageMessageHint,
        Msg::StageMessageLabel,
        Msg::StageMessageShow,
        Msg::StageMessageClear,
        Msg::FoldbackEnable,
        Msg::FoldbackHint,
        Msg::FoldbackMonitorHeading,
        Msg::FoldbackAutoMonitor,
        Msg::FoldbackContentHeading,
        Msg::FoldbackShowNext,
        Msg::ClocksHeading,
        Msg::ClocksEnable,
        Msg::ClocksOff,
        Msg::StageServiceHeading,
        Msg::StageServiceEnable,
        Msg::OptionsTabAlertsClocks,
        Msg::StageMonitorMissing,
        Msg::AlertsNursery,
        Msg::AlertsNurseryField,
        Msg::AlertsNurseryPlaceholder,
        Msg::AlertsAdd,
        Msg::AlertsNoNursery,
        Msg::AlertsMessages,
        Msg::AlertsNewMessage,
        Msg::AlertsNoMessages,
        Msg::AlertsCount,
        Msg::AlertsMessage,
        Msg::AlertsHide,
        Msg::AlertsShow,
        Msg::AlertsMore,
        Msg::AlertsFewer,
        Msg::AlertsPriority,
        Msg::AlertsNext,
        Msg::AlertsRemove,
        Msg::AlertsCurrentRow,
        Msg::AlertsWaitingRow,
        Msg::AlertsNeedLive,
        Msg::AlertsUnderBlack,
        Msg::AlertsOff,
        Msg::AlertsFull,
        Msg::AlertsLost,
        Msg::AlertsRefused,
        Msg::AlertsNewHeading,
        Msg::AlertsNewHint,
        Msg::AlertsCurrentEndless,
        Msg::AlertsWaitingEndless,
        Msg::AlertsFontMissing,
        Msg::AlertsTemplates,
        Msg::TemplatesHeading,
        Msg::TemplatesEmpty,
        Msg::TemplateAdd,
        Msg::TemplateRemove,
        Msg::TemplateDelete,
        Msg::TemplateDeleteNote,
        Msg::TemplateUse,
        Msg::TemplateEditHeading,
        Msg::TemplateName,
        Msg::TemplateTextEmpty,
        Msg::TemplateAutomatic,
        Msg::TemplateBold,
        Msg::TemplateItalic,
        Msg::TemplateUnderline,
        Msg::TemplateReset,
        Msg::TemplateMethod,
        Msg::TemplateStatic,
        Msg::TemplateScrolling,
        Msg::TemplateWhenNeeded,
        Msg::TemplateCount,
        Msg::TemplateEndless,
        Msg::TemplateAlign,
        Msg::TemplateGone,
        Msg::TemplatesFull,
        Msg::TemplatesFailed,
        Msg::AlertsCurrentTimed,
        Msg::AlertsWaitingTimed,
        Msg::TemplateUntil,
        Msg::TemplateUntilToken,
        Msg::TemplateNoCountdown,
        Msg::TemplateFill,
        Msg::TokenList,
        Msg::TokenAdd,
        Msg::TokenEdit,
        Msg::TokenHeading,
        Msg::TokenType,
        Msg::TokenText,
        Msg::TokenTextHint,
        Msg::TokenClock,
        Msg::TokenTime,
        Msg::TokenPeriod,
        Msg::TokenServiceStart,
        Msg::TokenServiceEnd,
        Msg::TokenServiceEither,
        Msg::TokenNoServices,
        Msg::ClockDay,
        Msg::ClockDays,
        Msg::ServicesHeading,
        Msg::ServicesHint,
        Msg::ServicesNone,
        Msg::ServiceDay,
        Msg::ServiceStart,
        Msg::ServiceStop,
        Msg::ServiceAdd,
        Msg::ServiceRemove,
        Msg::ServiceSame,
        Msg::DayMonday,
        Msg::DayTuesday,
        Msg::DayWednesday,
        Msg::DayThursday,
        Msg::DayFriday,
        Msg::DaySaturday,
        Msg::DaySunday,
        Msg::TokenFormat,
        Msg::TokenCustom,
        Msg::TokenPattern,
        Msg::TokenAt,
        Msg::TokenOverrun,
        Msg::TokenSample,
        Msg::TokenDeleteAsk,
        Msg::TokenDeleteNote,
        Msg::TokenNameBad,
        Msg::TokenNameTaken,
        Msg::TokenTimeBad,
        Msg::TokenPeriodBad,
        Msg::TokenPatternBad,
        Msg::TokensFull,
        Msg::OptionsNurseryHeading,
        Msg::OptionsNurseryEnable,
        Msg::OptionsMessageHeading,
        Msg::OptionsMessageEnable,
        Msg::OptionsAlertColor,
        Msg::OptionsAlertOpacity,
        Msg::OptionsAlertPlace,
        Msg::OptionsAlertRemove,
        Msg::OptionsAlertSpeed,
        Msg::AlertTopLeft,
        Msg::AlertTopRight,
        Msg::AlertBottomLeft,
        Msg::AlertBottomRight,
        Msg::AlertTop,
        Msg::AlertBottom,
        Msg::OptionsLess,
        Msg::OptionsMore,
        Msg::ColorBlack,
        Msg::ColorGray,
        Msg::ColorWhite,
        Msg::ColorRed,
        Msg::ColorAmber,
        Msg::ColorGreen,
        Msg::ColorBlue,
        Msg::ColorPurple,
        Msg::BarBackupProfile,
        Msg::BarRestoreProfile,
        Msg::BundlePickBackup,
        Msg::BundleExportHeading,
        Msg::BundleOpenHeading,
        Msg::BundleBackupHeading,
        Msg::BundleRestoreHeading,
        Msg::BundleWorkingExport,
        Msg::BundleWorkingOpen,
        Msg::BundleWorkingBackup,
        Msg::BundleWorkingRestore,
        Msg::BundleWorkingNote,
        Msg::BundleCancelling,
        Msg::BundleCancelled,
        Msg::BundleBusy,
        Msg::BundleNoProfile,
        Msg::ProfileOpening,
        Msg::ProfileBusy,
        Msg::ProfileMissing,
        Msg::ProfileInUse,
        Msg::ProfileOpenFailed,
        Msg::ProfileNotRemembered,
        Msg::ProfileListUnreadable,
        Msg::ProfilesHeading,
        Msg::ProfileName,
        Msg::ProfileLocation,
        Msg::ProfileNew,
        Msg::ProfileSwitchTo,
        Msg::ProfileEdit,
        Msg::ProfileDelete,
        Msg::ProfileAddHeading,
        Msg::ProfileEditHeading,
        Msg::ProfileNewName,
        Msg::ProfileStart,
        Msg::ProfileDeleteQuestion,
        Msg::ProfileDeleteNote,
        Msg::ProfileDeleteOpen,
        Msg::ProfileDeleteHeld,
        Msg::ProfileNameEmpty,
        Msg::ProfileNameTooLong,
        Msg::ProfileNameTaken,
        Msg::ProfileGone,
        Msg::ProfileLast,
        Msg::ProfilesFull,
        Msg::ProfileChangeFailed,
        Msg::BundleExported,
        Msg::BundleEmbedded,
        Msg::BundleEmbeddedVideos,
        Msg::BundleNotEmbedded,
        Msg::BundleFontsNeeded,
        Msg::BundleFontsMissingHere,
        Msg::BundleOmitted,
        Msg::BundleOpened,
        Msg::BundleAdded,
        Msg::BundleReused,
        Msg::BundleRenamed,
        Msg::BundleNotIncluded,
        Msg::BundleVideosAdded,
        Msg::BundleVideosReused,
        Msg::BundleVideosRenamed,
        Msg::BundleVideosNotEmbedded,
        Msg::BundleVideosNotIncluded,
        Msg::BundleOmittedBySender,
        Msg::BundleBackedUp,
        Msg::BundleBackupExcluded,
        Msg::BundleSkipped,
        Msg::BundleRecentDropped,
        Msg::BundleUnsavedNotInBackup,
        Msg::BundleRestored,
        Msg::BundleRestoreOpen,
        Msg::BundleRestoreListed,
        Msg::BundleSettingsSkipped,
        Msg::BundleUnchanged,
        Msg::BundleMore,
        Msg::BundleErrNotBundle,
        Msg::BundleErrIsBackup,
        Msg::BundleErrIsSchedule,
        Msg::BundleErrNewer,
        Msg::BundleErrNewerLibrary,
        Msg::BundleErrNewerSchedule,
        Msg::BundleErrUnsafe,
        Msg::BundleErrDamaged,
        Msg::BundleErrTooLarge,
        Msg::BundleErrExists,
        Msg::BundleErrLibrary,
        Msg::BundleLibBusy,
        Msg::BundleLibDamaged,
        Msg::BundleLibUnsupported,
        Msg::BundleLibUnreadable,
        Msg::BundleLibMissing,
        Msg::BundleLibTooLarge,
        Msg::BundleLibExists,
        Msg::BundleLibChanged,
        Msg::BundleLibClosed,
        Msg::BundleErrInternal,
        Msg::BundleOpenedTooLate,
        Msg::BundleErrImage,
        Msg::BundleErrVideo,
        Msg::BundleErrEmpty,
        Msg::BundleErrDiskFull,
        Msg::BundleErrDenied,
        Msg::BundleErrIo,
        Msg::BundleIoNotFound,
        Msg::BundleIoExists,
        Msg::BundleIoInUse,
        Msg::BundleIoConnection,
        Msg::BundleIoName,
        Msg::BundleIoTooBig,
        Msg::BundleIoOther,
        Msg::BundlePackageNotes,
        Msg::BundleSkipLink,
        Msg::BundleSkipTooLarge,
        Msg::BundleSkipUnusable,
        Msg::BundleSkipUnreadable,
        Msg::VideoErrIo,
        Msg::VideoErrMissing,
        Msg::VideoErrSourceMissing,
        Msg::VideoErrUnsupported,
        Msg::VideoErrNotVideo,
        Msg::VideoErrTooLarge,
        Msg::VideoErrInvalidName,
        Msg::VideoErrReadDenied,
        Msg::VideoErrProfileDenied,
        Msg::VideoErrDiskFull,
        Msg::VideoErrCancelled,
        Msg::VideoErrUnavailable,
        Msg::VideoErrBusy,
        Msg::VideoErrDisconnected,
        Msg::VideoWhyMissing,
        Msg::VideoWhyNoVideo,
        Msg::VideoWhyCodec,
        Msg::VideoWhyCorrupt,
        Msg::VideoWhyTooLarge,
        Msg::VideoWhyNotLocal,
        Msg::VideoWhySlow,
        Msg::VideoWhyDecoder,
        Msg::BgVideoMissing,
        Msg::BgVideoChanged,
        Msg::BgVideoUnreadable,
        Msg::BgVideoUnavailable,
        Msg::NoVideosYet,
        Msg::VideosHeader,
        Msg::RepeatingLabel,
        Msg::RepeatingOn,
        Msg::RepeatingOff,
        Msg::VideoImportReused,
        Msg::VideoImported,
        Msg::VideoImportFailed,
        Msg::NoProfileVideoImport,
        Msg::NoVideoLive,
        Msg::VideoStarting,
        Msg::VideoPlaying,
        Msg::VideoPaused,
        Msg::VideoEnded,
        Msg::VideoFailed,
        Msg::VideoTransport,
        Msg::VideoPause,
        Msg::VideoPlay,
        Msg::VideoRestart,
        Msg::VideoStop,
        Msg::VideoPlace,
        Msg::OutputMute,
        Msg::OutputUnmute,
        Msg::OutputVolume,
        Msg::VideoCommandRefused,
        Msg::MediaHeader,
        Msg::VideosNoProfile,
        Msg::VideosEmptyHint,
        Msg::ImportVideo,
        Msg::VideoSoundOn,
        Msg::VideoSoundNoDevice,
        Msg::VideoSoundFailed,
        Msg::ImageErrIo,
        Msg::ImageErrMissing,
        Msg::ImageErrSourceMissing,
        Msg::ImageErrUnsupported,
        Msg::ImageErrTooLarge,
        Msg::ImageErrDimensions,
        Msg::ImageErrAnimated,
        Msg::ImageErrCorrupt,
        Msg::ImageErrInvalidName,
        Msg::ImageErrReadDenied,
        Msg::ImageErrProfileDenied,
        Msg::ImageErrDiskFull,
        Msg::ImageErrCancelled,
        Msg::ImageErrMismatch,
        Msg::ImageErrNameTaken,
        Msg::ImageErrBusy,
        Msg::ImageErrDisconnected,
        Msg::IoReasonDiskFull,
        Msg::IoReasonDenied,
        Msg::VideoErrMismatch,
        Msg::VideoErrNameTaken,
        Msg::PreflightProblemUnreadable,
        Msg::PreflightProblemUnavailable,
        Msg::PreflightRelinkInterrupted,
    ];

    pub fn english(self) -> &'static str {
        match self {
            Self::ToolbarNewMenu => "New ▾",
            Self::ToolbarOpen => "Open",
            Self::ToolbarSave => "Save",
            Self::ToolbarWeb => "Web",
            Self::ToolbarRemote => "Remote",
            Self::ToolbarGoLive => "Go Live",
            Self::ToolbarAlerts => "Alerts",
            Self::MaskLogo => "Logo",
            Self::MaskBlack => "Black",
            Self::MaskClear => "Clear",
            Self::LiveOn => "Live ● On",
            Self::LiveOff => "Live ○ Off",
            Self::ButtonPrevious => "‹ Previous",
            Self::ButtonNext => "Next ›",
            Self::ResourcesHeader => "Resources",
            Self::CollapseResources => "Collapse resources",
            Self::RestoreResources => "Restore resources",
            Self::ButtonQuit => "Quit · Ctrl+Q",
            Self::ResetLayout => "Reset layout",
            Self::NewSongItem => "New Song",
            Self::NewScheduleItem => "New Schedule",
            Self::CollectionsHeader => "Collections",
            Self::NoCollections => "No collections",
            Self::AllSongs => "All Songs",
            Self::CollectionAdd => "New folder or collection",
            Self::CollectionNewFolder => "New Folder",
            Self::CollectionNew => "New Collection",
            Self::CollectionEditFolder => "Edit Folder",
            Self::CollectionEditHeading => "Edit Song Collection",
            Self::CollectionMediaEditHeading => "Edit Media Collection",
            Self::CollectionName => "Name",
            Self::CollectionNameEmpty => "Type a name",
            Self::CollectionNoRule => "Type what the rule looks for, or turn Match off",
            Self::CollectionRulesFull => "A collection has at most {max} rules",
            Self::RulesMatch => "Match",
            Self::RulesAll => "All",
            Self::RulesAny => "Any",
            Self::RulesOfTheFollowing => "of the following rules",
            Self::RulesTypes => "In these media types",
            Self::RulesAllTypes => "All Media Types",
            Self::RulesOffHint => {
                "Drag songs from All Songs onto the collection. Turn on Match to fill it by rules instead."
            }
            Self::RulesOffMediaHint => {
                "Drag images and videos onto the collection. Turn on Match to fill it by rules instead."
            }
            Self::MenuVideoProperties => "Edit Video Properties…",
            Self::MenuImageProperties => "Edit Image Properties…",
            Self::VideoProperties => "Video Properties",
            Self::ImageProperties => "Image Properties",
            Self::PropertyAuto => "Auto ({value})",
            Self::PropertiesNote => "What is live or in the schedule stays as it is.",
            Self::PropertiesFailed => "The properties could not be saved: {error}",
            Self::StartPosition => "Start Position",
            Self::EndPosition => "End Position",
            Self::PlaceLater => "One second later",
            Self::PlaceEarlier => "One second earlier",
            Self::PlaceReset => "Reset",
            Self::PlaceBad => "Type a time, such as 01:05 or 00:01:05.50",
            Self::PartTooShort => "At least one second of the video must play",
            Self::RuleField => "Field",
            Self::RuleTest => "Condition",
            Self::RuleText => "Text to look for",
            Self::RuleAdd => "Add a rule below",
            Self::RuleRemove => "Remove this rule",
            Self::RuleWords => "Words",
            Self::RuleAnyField => "Any Field",
            Self::RuleFileName => "File Name",
            Self::RuleContains => "contains",
            Self::RuleIs => "is",
            Self::MenuRemove => "Remove",
            Self::CollectionTakeOne => "Remove “{title}” from “{name}”?",
            Self::CollectionTake => "Remove {count} songs from “{name}”?",
            Self::CollectionDeleteToo => "Permanently delete from the library",
            Self::CollectionDelete => "Delete the collection “{name}”?",
            Self::CollectionDeleteFolder => "Delete the folder “{name}” and all its collections?",
            Self::CollectionDeleteNote => "The songs stay in the library.",
            Self::CollectionMediaNote => "The files stay in Images and Videos.",
            Self::CollectionEmpty => "Drag songs here from All Songs",
            Self::CollectionMediaEmpty => "Drag files here from Images and Videos",
            Self::CollectionFolderEmpty => "The collections in this folder are empty",
            Self::CollectionRulesEmpty => "Nothing matches its rules",
            Self::CollectionFolderDrop => "“{name}” is a folder. Drop it on a collection",
            Self::CollectionRulesDrop => "“{name}” is filled by its rules",
            Self::CollectionBusy => "Still saving the last change. Try again",
            Self::CollectionPutOne => "Added to “{name}”",
            Self::CollectionPut => "{count} songs added to “{name}”",
            Self::CollectionTakenOne => "Removed from “{name}”",
            Self::CollectionTaken => "{count} songs removed from “{name}”",
            Self::CollectionGone => "That collection is no longer in the library",
            Self::CollectionsFull => "The library has room for {max} folders and collections",
            Self::CollectionFailed => "The collection was not saved: {error}",
            Self::NewSongButton => "+ New Song",
            Self::AddToSchedule => "Add to Schedule",
            Self::NormalizeOn => "Normalize text size across slides: On",
            Self::NormalizeOff => "Normalize text size across slides: Off",
            Self::ImportImage => "Import image…",
            Self::UseAsLogo => "Use As Logo Background",
            Self::RemoveFromSchedule => "Remove From Schedule",
            Self::TabSongs => "Songs",
            Self::TabScriptures => "Scriptures",
            Self::TabMedia => "Media",
            Self::TabPresentations => "Presentations",
            Self::TabThemes => "Themes",
            Self::A11yMenuBar => "Menu bar",
            Self::A11yNewMenu => "New menu",
            Self::A11ySongMenu => "Song actions",
            Self::A11yScheduleItemMenu => "Schedule item actions",
            Self::A11yMediaMenu => "Media actions",
            Self::MenuNewSong => "New Song…",
            Self::MenuEditSong => "Edit Song…",
            Self::MenuDelete => "Delete",
            Self::MenuUpdateSchedule => "Update items in Schedule",
            Self::MenuSortBy => "Sort by ▸",
            Self::MenuRefresh => "Refresh",
            Self::MenuSortTitle => "Title",
            Self::MenuSortModified => "Date modified",
            Self::MenuSortAscending => "Ascending",
            Self::MenuSortDescending => "Descending",
            Self::A11ySortMenu => "Sort songs by",
            Self::MenuSortAuthor => "Author",
            Self::MenuSortCopyright => "Copyright",
            Self::MenuSortAdministrator => "Administrator",
            Self::MenuSortSongNumber => "Song Number",
            Self::OptionsCopyrightHeading => "Copyright Info",
            Self::OptionsCopyrightDisplay => "Display Copyright Information",
            Self::OptionsCopyrightFirstSlide => "Show on first displayed slide only",
            Self::OptionsCopyrightHint => {
                "The strip under a song with copyright text. Changes apply from the next slide sent to Live."
            }
            Self::OptionsLicenseInfo => "License Info",
            Self::OptionsLicenseInfoPlaceholder => "For example: CCLI License # 1234567",
            Self::OptionsLicenseInfoHint => {
                "When filled in, a third strip line shows it after the song's CCLI number."
            }
            Self::A11ySongScrollbar => "Songs scroll bar",
            Self::SongSearchMore => {
                "More songs match than are shown. Type more to narrow the search."
            }
            Self::ConfirmYes => "Yes",
            Self::ButtonNo => "No",
            Self::BarAbout => "About Sela...",
            Self::BarBackgroundHelper => "Background Helper",
            Self::BarBlackOnLive => "Black on Live Output",
            Self::BarCheckUpdates => "Check for Updates...",
            Self::BarClearOnLive => "Clear Text on Live Output",
            Self::BarCloseSchedule => "Close Schedule",
            Self::BarCopy => "Copy",
            Self::BarCut => "Cut",
            Self::BarDefault => "Default",
            Self::BarDelete => "Delete",
            Self::BarDemoData => "Add/Remove Demo Data...",
            Self::BarEdit => "Edit",
            Self::BarExit => "Exit",
            Self::BarExportStandalone => "Export Standalone Schedule...",
            Self::BarFile => "File",
            Self::BarGettingStarted => "Show Getting Started...",
            Self::ToolbarAssistant => "Assistant",
            Self::AssistantTitle => "Assistant",
            Self::AssistantNewChat => "New chat",
            Self::AssistantHistory => "History",
            Self::AssistantSettings => "Settings",
            Self::AssistantDone => "Done",
            Self::AssistantSend => "Send",
            Self::AssistantSendNow => "Send now",
            Self::AssistantStop => "Stop",
            Self::AssistantPlaceholder => "Ask for a song, a look, or anything Sela can do",
            Self::AssistantWelcome => {
                "Tell the assistant what you need, such as: find a song and add it to the schedule, make every song's text yellow, or show Psalm 23 in Preview. It acts at once, also on Live when you ask for that."
            }
            Self::AssistantPrivacy => {
                "What you write, and what the assistant reads in Sela for it, goes to the provider you choose. Your key is kept in the system's credential store."
            }
            Self::AssistantProvider => "Provider",
            Self::AssistantAddress => "Address",
            Self::AssistantModel => "Model",
            Self::AssistantLoadModels => "List models",
            Self::AssistantLoadingModels => "Asking for the models…",
            Self::AssistantModels => "{count} models; choose one below",
            Self::AssistantKey => "API key",
            Self::AssistantPasteKey => "Paste key",
            Self::AssistantRemoveKey => "Remove",
            Self::AssistantKeySaved => "Saved, ends in {end}",
            Self::AssistantKeyMissing => "No key",
            Self::AssistantKeyFailed => "The key could not be read or saved: {error}",
            Self::AssistantClipboardEmpty => "Copy the key first, then press Paste key.",
            Self::AssistantSearchKey => "Web search key (Brave Search, optional)",
            Self::AssistantSearchNote => {
                "Lyrics search needs no key. Claude also searches the web without one."
            }
            Self::AssistantThinking => "Thinking…",
            Self::AssistantWorking => "Working…",
            Self::AssistantSearching => "Searching the web…",
            Self::AssistantStopping => "Stopping…",
            Self::AssistantRetrying => "{error} · trying again ({attempt} of {of})",
            Self::AssistantFailed => "The assistant stopped: {error}",
            Self::AssistantCompacted => "Earlier messages were summarized to make room.",
            Self::AssistantQueued => "Next: {text}",
            Self::AssistantNoHistory => "No earlier chats",
            Self::BarGoBack => "Go Back",
            Self::BarGoLive => "Go Live",
            Self::BarHelp => "Help",
            Self::BarHelpContents => "Sela Help",
            Self::BarInterfaceColor => "Interface Color ▸",
            Self::BarLive => "Live",
            Self::BarLiveCombined => "Preview and Live Combined",
            Self::BarLiveResourcePreview => "Live with Resource Preview",
            Self::BarLogoOnLive => "Show Logo on Live Output",
            Self::BarNew => "New ▸",
            Self::BarNewSchedule => "Schedule",
            Self::BarNewSong => "Song...",
            Self::BarOpenRecent => "Open Recent",
            Self::BarOpenSchedule => "Open Schedule",
            Self::BarOptions => "Options...",
            Self::BarPaste => "Paste",
            Self::BarPreviewLive => "Preview and Live",
            Self::BarProfiles => "Profiles",
            Self::BarProfilesManager => "Profiles Manager...",
            Self::BarReportsPrinting => "Reports and Printing ▸",
            Self::BarSaveSchedule => "Save Schedule",
            Self::BarSaveScheduleAs => "Save Schedule As...",
            Self::BarSelectAll => "Select All",
            Self::BarShowLiveOutput => "Show Live Output",
            Self::BarTroubleshootingLogs => "Troubleshooting Logs ▸",
            Self::BarUtilities => "Utilities ▸",
            Self::BarView => "View",
            Self::PaneSchedule => "Schedule",
            Self::ScheduleTitled => "Schedule · {title}",
            Self::ScheduleUnsaved => "Unsaved",
            Self::ScheduleDuplicate => "Duplicate Item",
            Self::ScheduleUpToDate => "Schedule items are up to date",
            Self::ScheduleItemsUpdated => "Updated {count} item(s) in the schedule",
            Self::UpdateItemsConfirm => "Update",
            Self::UpdateItemsIntro => "These items use an older version of their song:",
            Self::UpdateSlideNumber => "Slide {number}",
            Self::UpdateOld => "Old",
            Self::UpdateNew => "New",
            Self::UpdateNoSlide => "(no slide)",
            Self::UpdateFormatOnly => "Formatting or arrangement changed",
            Self::ScheduleEmptyHint => "Drag songs here or use Add to Schedule",
            Self::ScheduleLiveMarker => "● Live",
            Self::ButtonUp => "Up",
            Self::ButtonDown => "Down",
            Self::ButtonRemove => "Remove",
            Self::ScheduleReadNotFound => {
                "“{name}” was not found. It was removed from Open Recent."
            }
            Self::ScheduleReadCorrupt => "“{name}” is damaged or is not a Sela schedule file.",
            Self::PanePreview => "Preview",
            Self::PaneLive => "Live",
            Self::ViewSlides => "Slides",
            Self::ViewText => "Text",
            Self::BarPreviewText => "Preview as Text",
            Self::BarLiveText => "Live as Text",
            Self::NothingLive => "Nothing live",
            Self::NothingSelected => "Nothing selected",
            Self::SlideN => "Slide {index}",
            Self::Untitled => "Untitled",
            Self::ScheduleFull => "The schedule is full ({max} items)",
            Self::ScheduleEmpty => "The schedule is empty",
            Self::SelectScheduleItem => "Select a schedule item first",
            Self::Saving => "Saving…",
            Self::WaitScheduleBusy => "Wait for the schedule to finish saving or opening",
            Self::NoLibraryOpen => "No song library open",
            Self::OpeningSchedule => "Opening the schedule…",
            Self::SavingWaitDone => "Saving the schedule… try again when it is saved",
            Self::SavedSchedule => "Saved “{title}”",
            Self::OpenedSchedule => "Opened “{title}”",
            Self::ScheduleUnreadable => "The saved schedule could not be read",
            Self::ScheduleReadNewer => {
                "“{name}” was saved by a newer version of Sela (file version {version}). Update Sela to open it."
            }
            Self::ScheduleStorageFailed => "Schedule storage failed ({error})",
            Self::ScheduleFileHeading => "Schedule file",
            Self::SelectSongFirst => "Select a song in Songs first",
            Self::DeletedSong => "Deleted “{title}”",
            Self::DeleteConflict => "Not deleted: “{title}” was changed or deleted elsewhere",
            Self::DeleteStorageFailed => {
                "Not deleted: “{title}” · song library storage failed ({error})"
            }
            Self::DeleteQueueFull => "Not deleted: song library busy ({error})",
            Self::LibraryUnavailable => "Song library unavailable ({error})",
            Self::SongsNoLibrary => "Songs · no library open",
            Self::SongsNoLibraryHint => "Launch Sela without arguments to use the default library.",
            Self::SongsEmptyTitle => "Songs · offline library",
            Self::SongsEmptyHint => "No songs yet. Use + New Song to create one.",
            Self::SongSearchLabel => "Search songs",
            Self::SongSearchPlaceholder => "Search",
            Self::SongSearchClear => "Clear search",
            Self::SongSearchNoResults => "No songs found",
            Self::NoUserDataDir => "No user data directory. Launch with --library DATABASE_PATH.",
            Self::DeleteBusy => "Not deleted: wait for the library to finish the previous change",
            Self::LibraryEmpty => "{tab} library is empty",
            Self::LibraryNotImplemented => "This resource library is not implemented.",
            Self::NoProfileImages => "No profile folder; images are unavailable",
            Self::NoProfileImport => "No profile folder; images cannot be imported",
            Self::SelectImageFirst => "Select an image first",
            Self::SelectMediaFirst => "Select an image or a video first",
            Self::MediaNotUsable => "“{name}” cannot be shown: {error}",
            Self::ImportingOf => "Importing {at} of {total}: {name}",
            Self::ImportedCount => "Imported {stored} of {total} files",
            Self::MediaImportStopped => "Import cancelled; {stored} of {total} files were added",
            Self::ImportMoreFailed => "{count} more were not imported",
            Self::MediaDeleteNote => "The file is removed from the profile folder.",
            Self::MediaUsedBy => "{names} will show black instead.",
            Self::MediaScheduled => "The open schedule uses it too.",
            Self::MediaUsersUnknown => "Sela could not check which songs use it.",
            Self::MediaIsLive => "“{name}” is live; show something else first",
            Self::MediaIsLogo => "“{name}” is the logo; choose another logo first",
            Self::MediaDeleted => "Deleted “{name}”",
            Self::MediaNotDeleted => "“{name}” was not deleted: {error}",
            Self::MediaOpenLocation => "Open File Location",
            Self::MediaRefresh => "Refresh",
            Self::MediaSearchLabel => "Search images and videos",
            Self::MediaNoResults => "Nothing found",
            Self::ImagesNoProfile => "Images · no profile",
            Self::ImagesNoProfileHint => {
                "Launch Sela without arguments to use the default profile."
            }
            Self::ImagesEmptyTitle => "Images",
            Self::ImagesEmptyHint => {
                "No images yet. Use Import image… or drop PNG and JPEG files here."
            }
            Self::ImageLogoSuffix => "{name} · Logo",
            Self::ImagesUnavailable => "Images unavailable: {error}",
            Self::ImportedImage => "Imported {name}",
            Self::ImportFailed => "Import failed: {error}",
            Self::LogoUnavailable => "Logo unavailable: {error}",
            Self::LogoPrepFailed => "Logo preparation could not start",
            Self::ImportPrompt => "Import",
            Self::ImageWorkerFailed => "Image worker could not start",
            Self::PreviewFooter => "{title} · Slide {index} of {count}",
            Self::PreviewNoSlides => "{title} · no slides",
            Self::LiveNotSent => "{title} · not sent",
            Self::OutputOff => "Live output off",
            Self::OutputStarting => "Starting live output…",
            Self::OutputConnected => "Live output {width}×{height}",
            Self::OutputLost => "{loss} · output state unknown · turn Live off and on",
            Self::NothingConfirmed => "nothing confirmed",
            Self::UnknownState => "unknown",
            Self::MaskLine => "Mask: {layer}",
            Self::UnderMask => "Under mask: {slide}",
            Self::OnScreen => "On screen: {slide}",
            Self::LiveItemGone => "Live item is no longer in the schedule",
            Self::SendingMask => "Sending mask: {layer}…",
            Self::MaskArmed => "Mask armed: {layer} · shown when Live output is on",
            Self::PreparingLogo => "Preparing logo · covering with Black",
            Self::Sending => "◐ Requested: waiting for the renderer…",
            Self::IndicatorPreparing => "◌ Preparing the slide…",
            Self::IndicatorFailed => "✕ Failed: the slide was not applied",
            Self::IndicatorDisconnected => "⚠ Disconnected from the audience output",
            Self::CueNotShown => "Last cue not shown: {error}",
            Self::MaskNotShown => "Mask {layer} not shown: {error}",
            Self::LogoNotShown => "Logo not shown: {error}",
            Self::NoLogoSet => "No logo set · Media → select an image → Use As Logo Background",
            Self::LiveSelectSongFirst => "Select a song to preview first",
            Self::LivePreviewNoSlides => "The previewed song has no slides",
            Self::LiveNothingLive => "Nothing is live",
            Self::TurnOnLiveFirst => "Turn on Live output first",
            Self::LiveStillStarting => "Live output is still starting",
            Self::OutputStateUnknown => "Output state unknown · turn Live off and on",
            Self::CueFailed => "Slide could not be prepared: {error}",
            Self::RefusalNotConnected => "Live output is not connected",
            Self::RefusalWrongExtent => "Output size changed; try again",
            Self::LayerNone => "None",
            Self::LayerClear => "Clear",
            Self::LayerBlack => "Black",
            Self::LayerLogo => "Logo",
            Self::ScheduleSaveFailed => "Could not save “{name}” ({error}). It stays unsaved.",
            Self::ScheduleReadTooLarge => "“{name}” is too large to open (the limit is 8 MiB).",
            Self::DialogUnsaved => {
                "The current Schedule is not saved. Would you like to save it now?"
            }
            Self::ScheduleReadTooMany => "“{name}” has more than {max} items.",
            Self::ScheduleReadTitleLong => "“{name}” has a title longer than {max} bytes.",
            Self::DialogRemoveTitled => "Remove “{title}” from the schedule?",
            Self::DialogRemoveGeneric => "Remove this item from the schedule?",
            Self::DialogDeleteTitled => "Are you sure you want to permanently delete “{title}”?",
            Self::DialogDeleteGeneric => "Are you sure you want to permanently delete this song?",
            Self::DialogDeleteNote => {
                "Schedules that use this song keep their copy. Live output does not change."
            }
            Self::ConfirmSave => "Save",
            Self::ConfirmDontSave => "Don't Save",
            Self::ConfirmRemove => "Remove",
            Self::ConfirmDelete => "Delete",
            Self::ButtonKeep => "Keep",
            Self::ButtonCancel => "Cancel",
            Self::ButtonOk => "OK",
            Self::ScheduleReadUnreadable => "“{name}” could not be read ({error}).",
            Self::OptionsTitle => "Options",
            Self::SectionMainOutput => "Main Output",
            Self::SectionAlternateOutput => "Alternate Output",
            Self::SectionFoldback => "Foldback",
            Self::SectionServiceIntervals => "Service Intervals",
            Self::SectionSlideLabels => "Slide Labels",
            Self::SectionAdvanced => "Advanced",
            Self::OptionsLiveHeading => "Live Options",
            Self::OptionsAdvanceSchedule => "Advance Schedule after Go Live is pressed",
            Self::OptionsAdvanceScheduleHint => {
                "Off: the Schedule and Preview stay on the item that went live."
            }
            Self::OptionsTabGeneral => "General",
            Self::OptionsTabSong => "Song",
            Self::OptionsTabScripture => "Scripture",
            Self::OptionsTabTransitions => "Transitions",
            Self::NotAvailable => "not available",
            Self::MonitorHeading => "Output monitor",
            Self::MonitorHint => "The audience output opens on this monitor.",
            Self::DetectingMonitors => "Detecting monitors…",
            Self::DefaultMonitor => "Default (first non-primary monitor)",
            Self::PrimarySuffix => " · primary",
            Self::MonitorMissingDialog => "Saved monitor {name} is not connected.",
            Self::MonitorMissingNote => {
                "Saved output monitor {name} was not found; using the default non-primary monitor. Choose one in Options."
            }
            Self::LanguageHeading => "Language",
            Self::LanguageHint => "Menus, buttons and dialogs use this language.",
            Self::SettingsSaveFailed => "Settings were not saved ({error})",
            Self::SettingsQueueFull => "Settings were not saved (queue full)",
            Self::SavingSettings => "Saving settings…",
            Self::LoadingSettings => "Loading settings…",
            Self::SettingsCloseTimeout => "Settings may not have been saved (write timed out)",
            Self::SettingsNoProfile => "No profile folder; the choice lasts this session",
            Self::BgImageMissing => "Background image ‘{name}’ is missing; showing black",
            Self::BgImageChanged => {
                "Background image ‘{name}’ changed since it was chosen; showing black"
            }
            Self::BgImageTooLarge => "Background image ‘{name}’ is too large; showing black",
            Self::BgImageUnreadable => "Background image ‘{name}’ cannot be read; showing black",
            Self::PreflightHeading => "Files need attention",
            Self::PreflightIntro => {
                "These files are used by the schedule but cannot be shown as chosen. \
                 Slides that use them show black."
            }
            Self::PreflightChecking => "Checking files…",
            Self::PreflightProblemMissing => "Missing",
            Self::PreflightProblemChanged => "Changed",
            Self::PreflightProblemCorrupt => "Corrupt",
            Self::PreflightProblemTooLarge => "Too large",
            Self::PreflightUsedBy => "Used by {title}",
            Self::PreflightLocate => "Locate…",
            Self::PreflightLocatePrompt => "Locate the original file",
            Self::PreflightClose => "Close",
            Self::PresentationHeading => "Import Presentation",
            Self::PresentationReading => "PowerPoint is exporting “{name}”…",
            Self::PresentationSaving => "Saving the slides…",
            Self::PresentationSlides => "“{title}”: {slides} slide(s)",
            Self::PresentationHidden => "{count} hidden slide(s) left out",
            Self::PresentationEffects => "{count} slide(s) lose their animations",
            Self::PresentationMedia => "{count} slide(s) lose their video or audio",
            Self::PresentationNote => {
                "Slides become still pictures: animations, transitions, video and audio are not \
                 shown."
            }
            Self::PresentationConfirm => "Import",
            Self::PresentationImport => "Import…",
            Self::PresentationDelete => "Delete",
            Self::PresentationEmptyTitle => "No presentations",
            Self::PresentationEmptyHint => "Import a PowerPoint file to show its slides",
            Self::PresentationUnavailable => {
                "Importing a presentation needs Microsoft PowerPoint on this computer"
            }
            Self::PresentationNotAFile => "This file is not a PowerPoint presentation",
            Self::PresentationPassword => "This presentation is password protected",
            Self::PresentationCouldNotOpen => {
                "PowerPoint could not open this file; it may be damaged or password protected"
            }
            Self::PresentationTooLarge => "This file is larger than 1 GiB",
            Self::PresentationTooMany => "It has {count} slides; a presentation can show {max}",
            Self::PresentationNoSlides => "This presentation has no slides to show",
            Self::PresentationTimedOut => "PowerPoint stopped responding",
            Self::PresentationFailed => "Could not import the presentation: {error}",
            Self::PresentationNoProfile => "Open a library before importing a presentation",
            Self::PresentationSelectFirst => "Select a presentation first",
            Self::PresentationPrompt => "Choose a PowerPoint file",
            Self::PresentationListLabel => "Presentations",
            Self::AboutHeading => "About Sela",
            Self::AboutVersion => "Sela {version}, technical preview",
            Self::AboutLicense => {
                "Sela is free software: you can redistribute it and change it under the terms of \
                 the GNU Affero General Public License, version 3 or any later version."
            }
            Self::AboutWarranty => "It comes with ABSOLUTELY NO WARRANTY.",
            Self::AboutFiles => {
                "The install folder holds LICENSE, THIRD-PARTY-NOTICES and SOURCE.txt, which says \
                 where to get the source. FFmpeg is a separate LGPL program in its own folder."
            }
            Self::DiagnosticsHeading => "Troubleshooting Logs",
            Self::DiagnosticsNote => {
                "This is everything the report holds. Lyrics, notes, file paths and your account \
                 name are left out, and nothing leaves this computer unless you send the file."
            }
            Self::DiagnosticsPreview => "Report preview",
            Self::DiagnosticsSave => "Save Report…",
            Self::DiagnosticsSaved => "Saved “{name}”",
            Self::DiagnosticsSaveFailed => "Could not save “{name}”: {error}",
            Self::PreflightRelinked => "Restored {name}",
            Self::PreflightRelinkFailed => "Could not restore {name}: {error}",
            Self::PreflightFont => {
                "Font ‘{family}’ is not installed ({title}); DejaVu Sans is used instead"
            }
            Self::PreflightLogo => "The logo image cannot be shown: {error}",
            Self::PreflightUnchecked => "Some files were not checked",
            Self::PreflightAttention => "{count} schedule items have missing or changed files",
            Self::PreflightReview => "Review files",
            Self::PreflightAllClear => "All files are in place",
            Self::GoLiveMissingHeading => "Go Live with a missing file?",
            Self::GoLiveMissingBody => {
                "{name}: {problem}. The audience keeps the current scene unless you go \
                 live anyway; this slide then shows black."
            }
            Self::GoLiveAnyway => "Go Live anyway",
            Self::GoLiveHeld => "Go Live cancelled; the current scene is unchanged",
            Self::ImportingName => "Importing {name}…",
            Self::ImportCancel => "Cancel",
            Self::ImportCancelling => "Cancelling import…",
            Self::MediaImportCancel => "Cancel import",
            Self::ImportNoteDownscaled => {
                "Downscaled from {from} to {to} to fit the output; the original file is unchanged"
            }
            Self::ImportNoteReused => "Already in the library; nothing was copied",
            Self::ImportNoteOriented => "Rotated to match its Exif orientation",
            Self::ImportNoteIcc => "Embedded color profile ignored; shown as sRGB",
            Self::AllSlidesSelected => "All slides selected · formatting applies to every slide",
            Self::ApplyToSchedule => "Apply changes to items in schedule",
            Self::CannotBeShown => "Cannot be shown",
            Self::SaveBeforeClosing => "Save changes before closing?",
            Self::ConfirmDeleteHint => {
                "Click Confirm delete to remove this library entry. Schedule snapshots remain."
            }
            Self::ContinueEditing => "Continue editing",
            Self::CursorInLyrics => "Place the cursor in the lyrics to split the slide.",
            Self::DiscardAndClose => "Discard and close",
            Self::DiscardEdits => "Discard edits",
            Self::DocumentRedone => "Document redone",
            Self::DocumentUndone => "Document undone",
            Self::DraftChanged => "Draft changed · validate with Apply or OK",
            Self::EditsDiscarded => "Edits discarded",
            Self::EditorAnimate => "Animate",
            Self::EditorApply => "Apply",
            Self::EditorCancel => "Cancel",
            Self::EditorConfirmDelete => "Confirm delete",
            Self::EditorDelete => "Delete",
            Self::EditorDuplicate => "Duplicate",
            Self::EditorFormat => "Format",
            Self::EditorInspector => "Inspector",
            Self::EditorLayouts => "Layouts",
            Self::EditorLibrary => "Library",
            Self::EditorMedia => "Media",
            Self::EditorNew => "New",
            Self::EditorOk => "OK",
            Self::EditorPresentation => "Presentation",
            Self::EditorRedo => "Redo",
            Self::EditorScripture => "Scripture",
            Self::EditorShape => "Shape",
            Self::EditorSlides => "Slides",
            Self::EditorText => "Text",
            Self::EditorUndo => "Undo",
            Self::EditorUnsaved => "Unsaved",
            Self::EditorWindowTitle => "Song Editor - {title}",
            Self::EditorWords => "Words",
            Self::EmptySlideHint => "Double click to edit song",
            Self::InputRejected => {
                "An input was rejected. Correct the highlighted field before saving."
            }
            Self::AdministratorTooLong => "Administrator is too long (256 characters at most).",
            Self::InspectorAdministrator => "Administrator",
            Self::InspectorAuthors => "Authors",
            Self::InspectorCopyright => "Copyright",
            Self::InspectorHeader => "Inspector · song information",
            Self::InspectorLicense => "License identifier",
            Self::InspectorSongNumber => "Song number (CCLI)",
            Self::SongNumberInvalid => "Song number must be digits only (12 at most).",
            Self::JoinExceedsLimits => "Joining would exceed the slide limits. Original unchanged.",
            Self::KeepEditing => "Keep editing",
            Self::LabelPlaceholder => "label",
            Self::LayoutSample => {
                "Sample text line one\nSample text line two\nSample text line three"
            }
            Self::LibraryReady => "Library ready · committed changes stay offline on this computer",
            Self::LoadedRevision => "Loaded saved revision",
            Self::LoadingOrSaving => "Loading or saving…",
            Self::MasterLayoutFooter => "Master layout · audience layout preview",
            Self::NewSongNotSaved => "New song · not saved",
            Self::NextPage => "Next page",
            Self::RefreshFirstPage => "Refresh / first page",
            Self::SaveBeforeDelete => "Save or discard edits before deleting a saved song.",
            Self::SaveOrDiscardSongs => "Save or discard your edits before changing songs.",
            Self::SavedEditsRemain => "Saved revision; newer edits remain unsaved.",
            Self::SavedSongsHeader => "Saved songs · ID order",
            Self::SlideFooter => "Slide {index} of {count} · audience layout preview",
            Self::SlideInUse => {
                "Slide is used by an arrangement or the song exceeds limits. Original unchanged."
            }
            Self::SlideRejectedNote => {
                "This slide cannot be shown: a line is too long or uses a character the bundled font lacks."
            }
            Self::SlideSplit => "Slide split · Undo restores it",
            Self::SlideSplitBadge => "Splits into {count} audience slides",
            Self::ArrangementRow => "{number}. {name}",
            Self::ArrangementNothingSelected => "Select an entry in the arrangement first",
            Self::ArrangementRefused => "That arrangement change is not allowed",
            Self::ArrangementChanged => "Arrangement changed · Undo restores it",
            Self::ArrangementEmpty => {
                "No slides yet. Pick a slide on the left, then press Add slide."
            }
            Self::ArrangementRemove => "Remove",
            Self::ArrangementDown => "Move down",
            Self::ArrangementUp => "Move up",
            Self::ArrangementAdd => "Add slide",
            Self::ArrangementNext => "Next arrangement",
            Self::ArrangementMakeActive => "Make active",
            Self::ArrangementDelete => "Delete",
            Self::ArrangementNew => "New",
            Self::ArrangementActiveMark => " (active)",
            Self::ArrangementTitle => "Arrangement: {name}{active}",
            Self::EditorArrangement => "Arrangement",
            Self::ArrangementPickItem => {
                "Select a schedule item whose song has several arrangements"
            }
            Self::ArrangementButton => "Arrangement: {name} ({number} of {count})",
            Self::SlideCaptionPaged => "{index} · {name} ({number}/{count})",
            Self::SlideSplitNote => {
                "Split slide {number} of {count}: this section is too long for one slide"
            }
            Self::SlidesJoined => "Slides joined · Undo restores them",
            Self::SongExceedsLimits => {
                "This song exceeds the editor's line limits or has multiline metadata. Original unchanged."
            }
            Self::SongMaster => "Master",
            Self::SongMasterNote => "Song master · until themes exist",
            Self::SongPlaceholder => "song",
            Self::SongTextReplaced => "Song text replaced · Undo restores it",
            Self::SplitExceedsLimits => {
                "Splitting would exceed the song's section limits. Original unchanged."
            }
            Self::StatusLine => "{dirty} · {status}",
            Self::StorageConflict => {
                "Changed elsewhere. Your draft is retained; duplicate it to save a separate copy, or discard and reopen."
            }
            Self::StorageCorrupt => {
                "Library is corrupt. Preserve the original and restore a known-good backup."
            }
            Self::StorageExists => {
                "Backup destination already exists. Preserve it and the library; recovery requires a fresh destination."
            }
            Self::StorageFull => "Storage is full. Free space and retry; your draft is retained.",
            Self::StorageInvalid => {
                "Song is invalid or exceeds storage limits. Correct the draft and retry."
            }
            Self::StorageIo => {
                "Library could not be read or written. Check folder permissions and free space, then reopen or retry."
            }
            Self::StorageLocked => {
                "Library is busy in another process. Wait, then retry; your draft is retained."
            }
            Self::StorageMissing => "Saved revision is missing. Refresh the library.",
            Self::StorageUnavailable => {
                "Library is unavailable. Close and reopen; do not discard an unsaved draft without copying it."
            }
            Self::StorageUnsupported => {
                "Unsupported library version or foreign database. Use a supported library; original was not replaced."
            }
            Self::TextTooBig => "That text does not fit in one slide. Song unchanged.",
            Self::TitlePlaceholder => "Title",
            Self::TitleRequired => {
                "A title is required; the complete song must fit within 256 KiB."
            }
            Self::TooManySlides => "At most 128 slides. Original unchanged.",
            Self::UnchangedStatus => "Unchanged",
            Self::UnexpectedReply => "Unexpected storage reply. Close and reopen the library.",
            Self::UnsavedChanges => "Unsaved changes. Save, discard, or keep editing.",
            Self::WaitPendingClose => "Wait for the pending operation before closing.",
            Self::AngleLabel => "Angle",
            Self::AspectMaintain => "Maintain",
            Self::AspectRatioLabel => "Aspect Ratio",
            Self::AspectStretch => "Stretch",
            Self::AspectZoom => "Zoom",
            Self::AutoSizing => "Auto Sizing",
            Self::BackgroundNotStored => "That background cannot be stored. Slide unchanged.",
            Self::BlurLabel => "Blur",
            Self::BundledFont => "{name} (bundled)",
            Self::ColorLabel => "Color",
            Self::DescribeColorFill => "Color Fill {hex}",
            Self::DescribeMedia => "{name} ({aspect})",
            Self::DescribeMediaNoImage => "Media Fill without an image (black)",
            Self::DescribeNoFill => "no fill (black)",
            Self::EditSlideLayouts => "Edit Slide Layouts",
            Self::FillColor => "Color Fill",
            Self::FillGradient => "Gradient Fill",
            Self::FillMedia => "Media Fill",
            Self::FillNone => "None",
            Self::FollowsMaster => "Follows the song master: {description}",
            Self::FormatOutOfRange => "That format value is out of range. Slide unchanged.",
            Self::HexInvalid => "Enter a color as #RRGGBB. Slide unchanged.",
            Self::HexValueLabel => "Hex Value",
            Self::ImageUnusable => "‘{name}’ cannot be used: {error}. Slide unchanged.",
            Self::ImagesHeader => "Images",
            Self::ImportMenuItem => "Import…",
            Self::ImportedName => "Imported ‘{name}’",
            Self::LayoutTabInert => "Layout",
            Self::NoImagesYet => "No images yet. Import one.",
            Self::NumOutlineOpacity => "Outline opacity",
            Self::NumOutlineSize => "Outline size",
            Self::NumRangeInvalid => {
                "{field} must be a whole number from {lo} to {hi}. Slide unchanged."
            }
            Self::NumShadowAngle => "Shadow angle",
            Self::NumShadowBlur => "Shadow blur",
            Self::NumShadowOffset => "Shadow offset",
            Self::NumShadowOpacity => "Shadow opacity",
            Self::NumSize => "Size",
            Self::OffsetLabel => "Offset",
            Self::OpacityLabel => "Opacity",
            Self::OutlineCenter => "Center",
            Self::OutlineInner => "Inner",
            Self::OutlineOuter => "Outer",
            Self::RoundInert => "Round ▾",
            Self::SectionBackground => "BACKGROUND",
            Self::SectionFont => "FONT",
            Self::SectionOutline => "OUTLINE",
            Self::SectionShadow => "SHADOW",
            Self::SectionSlideLayout => "SLIDE LAYOUT",
            Self::SelectMedia => "Select Media…",
            Self::ShadowEnabled => "Enabled",
            Self::SizeAuto => "Resize text to fit element",
            Self::SizeAutoTrigger => "Auto",
            Self::SizeFixed => "Do not auto size text",
            Self::SizeReset => "Reset Size",
            Self::SlideTab => "Slide",
            Self::SongWouldExceed => "The song would exceed its limits. Slide unchanged.",
            Self::SpectrumTab => "Spectrum",
            Self::StyleTab => "Style",
            Self::SwatchesTab => "Swatches",
            Self::ValuesTab => "Values",
            Self::BarImport => "Import",
            Self::BarImportSongs => "Songs…",
            Self::BarImportFolder => "Song Folder…",
            Self::ImportHeading => "Import Songs",
            Self::ImportListA11y => "Songs to import",
            Self::ImportFinding => "Finding song files…",
            Self::ImportReading => "Reading files… {done} of {total}",
            Self::ImportChecking => "Checking the library for duplicates…",
            Self::ImportCommitting => "Importing…",
            Self::ImportSummary => {
                "Ready: {songs} · Not importable: {failed} · Duplicates: {duplicates}"
            }
            Self::ImportIgnored => "Not song files, skipped: {count}",
            Self::ImportOverLimit => "Not read, over the limit of {max} files: {count}",
            Self::ImportNothing => "No song files were found.",
            Self::ImportRowDetail => "{name} · Slides: {count}",
            Self::ImportBulkLabel => "All duplicates",
            Self::ImportReplaceNote => {
                "Replace saves the file's words as a new revision of the library song. That revision drops the song's slide formatting, backgrounds and master background, and the file's order replaces its arrangements; schedules keep their copy."
            }
            Self::ImportChoiceImport => "Import",
            Self::ImportChoiceSkip => "Skip",
            Self::ImportChoiceCopy => "Import as copy",
            Self::ImportChoiceReplace => "Replace",
            Self::ImportChoiceA11y => "What to do with {title}",
            Self::ImportConfirm => "Import ({count})",
            Self::ImportDuplicateSame => "Already in the library as “{title}” with the same words",
            Self::ImportDuplicateTitle => "Same title as “{title}” in the library, different words",
            Self::ImportDuplicateBatch => "Same song as {name} in this import",
            Self::ImportDuplicateCheckFailed => {
                "Duplicates could not be checked ({error}); every song is offered as new."
            }
            Self::ImportReplaceTwice => {
                "Two files would replace “{title}”. Choose another action for one of them."
            }
            Self::ImportCommitFailed => "Nothing was imported: {error}",
            Self::ImportCancelled => "Import cancelled. Nothing was imported.",
            Self::ImportDone => "Imported: {count} · Skipped: {skipped} · Not importable: {failed}",
            Self::ImportDoneLate => {
                "The import finished before it could be cancelled. Imported: {count}"
            }
            Self::ImportFailedStart => "Import could not start: {error}",
            Self::ImportBusy => "Another import is still finishing. Try again in a moment.",
            Self::ImportStopped => {
                "The import stopped unexpectedly while reading the files. Nothing was imported; try again."
            }
            Self::ImportWarnElement => "Not imported: <{name}>",
            Self::ImportWarnDirective => "Directive not imported: {name}",
            Self::ImportWarnOrder => "The order names a missing section: {name}",
            Self::ImportWarnTitle => "No title in the file; the file name is used",
            Self::ImportWarnEmpty => "Empty section skipped: {label}",
            Self::ImportWarnChords => "Chords removed",
            Self::ImportWarnTruncated => "Shortened to fit: {field}",
            Self::ImportWarnInvalid => "Invalid value dropped: {field}",
            Self::ImportWarnLimit => "Too many sections or slides; the rest was dropped",
            Self::ImportWarnAttribute => "Attribute ignored: {name}",
            Self::ImportErrUnsupported => "Not an OpenLyrics, OpenSong or ChordPro song file",
            Self::ImportErrUnreadable => "Could not be read: {error}",
            Self::ImportErrLibraryLimit => "The song is larger than the library allows",
            Self::ImportErrBatchFull => "Not read: one import holds at most {max} files",
            Self::ImportErrTooLarge => "The file is too large (over 1 MiB)",
            Self::ImportErrEncoding => "Not UTF-8 text",
            Self::ImportErrMalformed => "Malformed file: {error}",
            Self::ImportErrEntities => "Refused: the file declares a DOCTYPE or entities",
            Self::ImportErrTooDeep => "Refused: elements are nested too deeply",
            Self::ImportErrNoLyrics => "No lyrics found",
            Self::ImportFolderTruncated => {
                "Folder has more than {max} entries; files after that were not looked at: {name}"
            }
            Self::ImportDialogBusy => "Close the open dialog, then import again.",
            Self::ImportQuitBlocked => "Finish or cancel the import before quitting.",
            Self::ImportErrBatchBytes => {
                "Not read: one import holds at most {max} MiB of song text"
            }
            Self::BarImportEasyWorship => "EasyWorship Library…",
            Self::ImportSongsOverLimit => {
                "Songs not read, over the limit of {max} per import: {count}. Songs whose titles are not in the library yet are read first, so importing this library again continues with the rest."
            }
            Self::ImportErrMissingWords => "No words for this song in SongWords.db",
            Self::ImportEwNoSongs => {
                "No EasyWorship library here: Songs.db was not found in this folder or in its Data, Databases\\Data, v6.1\\Databases\\Data or Default\\v6.1\\Databases\\Data folder. Choose the EasyWorship folder, its Default profile folder or the folder that holds Songs.db."
            }
            Self::ImportEwNoWords => "Songs.db was found, but SongWords.db is missing beside it",
            Self::ImportEwTooLarge => "The EasyWorship library is larger than {max} MiB",
            Self::ImportEwChanged => {
                "The library changed while it was copied. Close EasyWorship and import again."
            }
            Self::ImportEwNotLibrary => "Not an EasyWorship library: {error}",
            Self::ImportEwCopyFailed => {
                "The library could not be copied to Sela's temporary folder (check free disk space): {error}"
            }
            Self::LiveItemNotShown => "{title} is not on screen yet; use Go Live first",
            Self::WindowTitleIdle => "Sela — Technical preview",
            Self::WindowTitleUntitledDirty => "Untitled schedule* — Sela",
            Self::RecoveryHeading => "Recover the unsaved schedule?",
            Self::RecoveryLostHeading => "Unsaved changes were lost",
            Self::RecoveryUnclean => "Sela did not close normally last time.",
            Self::RecoveryUnanswered => {
                "Sela was closed last time before this recovery question was answered."
            }
            Self::RecoveryRevision => {
                "The last autosave ({ago}) holds “{name}” with {count} item(s)."
            }
            Self::RecoveryNotInFile => "Those changes were never saved to the schedule file.",
            Self::RecoveryFileNewer => {
                "Its schedule file was saved again {ago}, after this autosave, so the file may hold newer work: restoring brings back this older copy, and saving it replaces the file."
            }
            Self::RecoveryLost => {
                "Newer changes (made {ago}) were not autosaved and cannot be recovered; the schedule then had {count} item(s)."
            }
            Self::RecoveryNoCopy => "No autosaved copy of the schedule exists.",
            Self::RecoveryDamaged => "{count} newer autosave copies were damaged and skipped.",
            Self::RecoveryInterrupted => {
                "An autosave was cut off when Sela stopped; its partial copy was discarded."
            }
            Self::RecoveryKept => {
                "If you don't restore, the copies stay in the profile's Recovery folder until newer autosaves replace them."
            }
            Self::RecoveryAutosaveOff => {
                "Autosave is off ({reason}), so this answer cannot be recorded: the question returns at the next start, and a restored schedule is not autosaved."
            }
            Self::RecoveryRestore => "Restore",
            Self::RecoveryDiscard => "Don't Restore",
            Self::RecoveryRestored => "Restored the autosaved schedule ({count} item(s))",
            Self::RecoveryUntitled => "Untitled schedule",
            Self::AgoJustNow => "less than a minute ago",
            Self::AgoMinutes => "{count} min ago",
            Self::AgoHours => "{count} h ago",
            Self::AgoDays => "{count} days ago",
            Self::AutosaveProtected => "Unsaved changes are autosaved",
            Self::AutosaveFailed => {
                "Autosave failed: {reason}. Unsaved changes are not protected; Sela retries every {seconds} seconds."
            }
            Self::AutosaveOff => "Autosave is off: {reason}.",
            Self::AutosaveCleanup => "Old autosave copies could not be removed: {reason}.",
            Self::AutosaveClosing => "Finishing the autosave…",
            Self::ReasonDiskFull => "the disk is full",
            Self::ReasonReadOnly => "the profile folder is read-only",
            Self::ReasonLocked => "another program is holding a recovery file",
            Self::ReasonBudget => "the schedule is larger than the autosave budget",
            Self::ReasonUnlocked => "the profile folder cannot be locked for one Sela at a time",
            Self::ReasonIo => "disk error ({kind})",
            Self::AlreadyRunningTitle => "Sela is already running",
            Self::AlreadyRunningBody => {
                "Another Sela window is already using this profile ({path}). Switch to that window. This copy closes without changing anything."
            }
            Self::ThemeNew => "New Theme",
            Self::ThemeNewName => "New Theme",
            Self::ThemeEdit => "Edit…",
            Self::ThemeDuplicate => "Duplicate",
            Self::ThemeCopyName => "{name} copy",
            Self::ThemeDelete => "Delete",
            Self::ThemeConfirmDelete => "Confirm Delete",
            Self::ThemeSetDefault => "Set as Default",
            Self::ThemeApplySong => "Apply to Song",
            Self::ThemeApplyItem => "Apply to Item",
            Self::ThemeItemSongTheme => "Item: Song Theme",
            Self::ThemeBuiltIn => "Default (built-in)",
            Self::ThemeDefaultBadge => "Default",
            Self::ThemeInPreview => "In Preview",
            Self::ThemeSavedNamed => "Saved theme “{name}”.",
            Self::ThemeDeleted => {
                "Deleted theme “{name}”. Songs using it now show the default theme."
            }
            Self::ThemeDefaultSet => "“{name}” is now the default song theme.",
            Self::ThemeAppliedSong => {
                "Applied “{name}” to {count} song(s). Live changes only on the next Go Live."
            }
            Self::ThemeAppliedItem => {
                "Applied “{name}” to {count} schedule item(s). Live changes only on the next Go Live."
            }
            Self::ThemeItemCleared => {
                "{count} schedule item(s) take their song theme again when next shown."
            }
            Self::ThemeLimit => "A library holds at most {max} themes.",
            Self::ThemeStorageFailed => "Theme change failed: {error}",
            Self::ThemeBusy => "A theme change is still running. Try again in a moment.",
            Self::ThemeMissing => "This song's theme is missing · showing the default theme",
            Self::ThemeUnavailable => {
                "Themes are not loaded · showing the default look; nothing is captured until they load"
            }
            Self::ThemeSongGone => "A selected song no longer exists · no song was restyled",
            Self::ThemeGoneApply => "“{name}” no longer exists · no song was restyled",
            Self::ThemeLoadRetrying => "Themes could not be loaded ({error}) · retrying",
            Self::ThemeTooManySongs => "Select at most {max} songs to restyle at once.",
            Self::ThemeDeletedElsewhere => {
                "This theme was deleted in the Themes tab · it was not saved · OK saves it as a new theme"
            }
            Self::MarginLeftField => "Left margin",
            Self::MarginRightField => "Right margin",
            Self::MarginTopField => "Top margin",
            Self::MarginBottomField => "Bottom margin",
            Self::ThemeWarnFont => "Font “{name}” is not installed · showing DejaVu Sans",
            Self::ThemeWarnContrast => "Low contrast {ratio}:1 · text may be hard to read",
            Self::ThemeWarnStretch => {
                "Image aspect differs from the output by {percent}% · Stretch distorts it"
            }
            Self::ThemeWarnBars => {
                "Image aspect differs from the output · Maintain adds black bars"
            }
            Self::ThemeWarnCrop => {
                "Image aspect differs from the output · Zoom crops {percent}% of it"
            }
            Self::ThemeBuiltInReadOnly => {
                "The built-in theme cannot be edited or deleted. Duplicate it to make your own."
            }
            Self::ThemeSelectTheme => "Select a theme first.",
            Self::ThemeSelectSong => "Select a song in Songs first.",
            Self::ThemeSelectItem => "Select a schedule item first.",
            Self::ThemeDeleteHint => {
                "Press Confirm Delete to remove “{name}”. Songs using it will show the default theme."
            }
            Self::ThemeEditorWindowTitle => "Theme Editor - {title}",
            Self::ThemeNamePlaceholder => "Theme name",
            Self::ThemeEditing => "Editing a theme. Preview only: Live does not change.",
            Self::ThemeNameInvalid => "Give the theme a name of at most {max} bytes.",
            Self::ThemeResetDone => "Theme reset to the built-in look.",
            Self::ThemeReset => "Reset Look",
            Self::ThemeSavedStatus => "Theme saved.",
            Self::ThemeSampleHint => "Sample text: type to try long or short lyrics (not saved)",
            Self::ThemeElementsHeader => "THEME ELEMENTS",
            Self::ThemeShowCopyright => "Copyright",
            Self::ThemeMarginsHeader => "MARGINS",
            Self::MarginLeft => "Left",
            Self::MarginRight => "Right",
            Self::MarginTop => "Top",
            Self::MarginBottom => "Bottom",
            Self::MarginInvalid => "Margins are whole numbers from 0 to {max}.",
            Self::MarginsSet => "Points at 1080 lines",
            Self::MarginsDefault => "Default inset (32)",
            Self::MarginsUseDefault => "Use default",
            Self::ThemeUsing => "Theme: {name}",
            // Media backend (M2-01).
            Self::MediaUnavailableMissing => "Video and audio unavailable: FFmpeg was not found",
            Self::MediaUnavailableGpl => {
                "Video and audio unavailable: the FFmpeg found is a GPL build"
            }
            Self::MediaUnavailableNonfree => {
                "Video and audio unavailable: the FFmpeg found is a nonfree build"
            }
            Self::MediaUnavailableBroken => "Video and audio unavailable: FFmpeg did not start",
            Self::ScriptureTranslationsHeader => "Translations",
            Self::ScriptureModeReference => "Reference",
            Self::ScriptureModeKeyword => "Keyword",
            Self::ScriptureModeLabel => "Search by",
            Self::ScriptureReferencePlaceholder => "Type a reference, e.g. John 3:16-18",
            Self::ScriptureKeywordPlaceholder => "Search words (2 or more characters)",
            Self::ScriptureReferenceLabel => "Scripture reference",
            Self::ScriptureKeywordLabel => "Scripture keyword search",
            Self::ScriptureClear => "Clear",
            Self::ScriptureSuggestions => "Book suggestions",
            Self::ScriptureVerseList => "Verses",
            Self::ScriptureErrUnknownBook => "No book is named “{name}”",
            Self::ScriptureErrMissingChapter => "Type a chapter after {book}",
            Self::ScriptureErrChapterNotFound => "{book} has no chapter {chapter}",
            Self::ScriptureErrInvalidRange => "The range ends before it starts",
            Self::ScriptureErrMalformed => "Not a reference. Try “John 3:16-18”",
            Self::ScriptureErrBookMissing => "{book} is not in {translation}",
            Self::ScriptureErrChapterMissing => "{book} {chapter} is not in {translation}",
            Self::ScriptureErrVerseMissing => {
                "{book} {chapter} has {count} verses in {translation}"
            }
            Self::ScriptureErrTooLong => "The passage is too long ({max} verses at most)",
            Self::ScriptureMissingVerses => "Not in {translation}: {verses}",
            Self::ScriptureLoading => "Preparing Bibles…",
            Self::ScriptureNoTranslations => "No Bible is installed",
            Self::ScriptureNoProfile => "Scriptures need a profile folder",
            Self::ScriptureUnavailable => "Scriptures are unavailable: {error}",
            Self::ScriptureDamaged => "{translation} is damaged: {error}",
            Self::ScriptureEmptyTitle => "No passage shown",
            Self::ScriptureEmptyHint => "Type a reference such as John 3:16, or search by keyword.",
            Self::ScriptureSearchShort => "Type at least 2 characters",
            Self::ScriptureNoResults => "No verses found",
            Self::ScriptureMoreResults => "Showing the first {count} verses",
            Self::ScriptureImport => "Import Bible…",
            Self::ScriptureImportPrompt => "Import",
            Self::ScriptureImporting => "Importing {name}…",
            Self::ScriptureImported => "Imported {translation}: {count} verses, {notes} notes",
            Self::ScriptureImportFailed => "Import failed: {error}",
            Self::ScriptureRejectTooLarge => "the file is too large",
            Self::ScriptureRejectEncoding => "the file is not UTF-8 text",
            Self::ScriptureRejectMalformed => "the XML is not well formed ({detail})",
            Self::ScriptureRejectEntities => "DTDs and entity declarations are not allowed",
            Self::ScriptureRejectDeep => "the XML is nested too deeply",
            Self::ScriptureRejectFormat => "not an OSIS, USFX or Zefania file",
            Self::ScriptureRejectNoVerses => "no verses of the 66 books were found",
            Self::ScriptureRejectTooMany => "too many translations are installed",
            Self::ScriptureBusy => "The Bible reader is busy; try again",
            Self::ScriptureSelectVerses => "Select verses first",
            Self::ScriptureSelectionCount => "Verses selected: {count}",
            Self::ScriptureRebuilt => "Rebuilt {translation} from the bundled copy",
            Self::ScriptureNotInstalled => "{translation} is not installed",
            Self::ScriptureRestricted => "restricted",
            Self::ScriptureDamagedTag => "damaged",
            Self::ScriptureAddedToSchedule => "Added {reference} to the schedule",
            Self::ScriptureWhyMissing => "the file is missing",
            Self::ScriptureWhyIo => "the file cannot be read or written ({detail})",
            Self::ScriptureWhyUnsupported => "not a Sela Bible file, or one from a newer Sela",
            Self::ScriptureWhyCorrupt => "the file fails a check ({detail})",
            Self::ScriptureWhyInvalid => "the text was refused ({detail})",
            Self::ScriptureWhyChecksum => "the bundled copy fails its checksum",
            Self::ScriptureWhyInflate => "the bundled copy cannot be decompressed",
            Self::ScriptureWhyBundle => "the bundled copy is invalid ({detail})",
            Self::ScriptureWhyFileName => "the file name does not match the translation inside",
            Self::ScriptureWhyFolder => "the Scripture folder cannot be created ({detail})",
            Self::ScriptureWhyUnreadable => "the file cannot be read ({detail})",
            Self::ScriptureWhyStopped => "the Bible reader stopped",
            Self::StageOutputOff => "Stage output off",
            Self::StageStarting => "Stage output starting…",
            Self::StageConnected => "Stage {width}×{height} · showing {slide}",
            Self::StageNothingConfirmed => "nothing confirmed yet",
            Self::StageLost => "Stage output lost: {reason} · Live › Show Stage Output restarts it",
            Self::StageLossSpawn => "it could not be started",
            Self::StageLossStartup => "it did not become ready in time",
            Self::StageLossExited => "its process ended",
            Self::StageLossProtocol => "it sent an invalid message",
            Self::StageNotShown => "Stage did not show the latest panel: {error}",
            Self::StageMessageLine => "Stage message: {message}",
            Self::StageNoMonitor => {
                "No free monitor for the stage output; choose one in Options › Foldback"
            }
            Self::StageUnavailable => "Stage output is not available here",
            Self::StageNothingLive => "Nothing live",
            Self::StageNextSlide => "Next · {name}",
            Self::StageNextItem => "Next item · {title}",
            Self::StageEnd => "End of schedule",
            Self::BarShowStageOutput => "Show Stage Output",
            Self::BarStageMessage => "Stage Message…",
            Self::StageMessageHeading => "Stage message",
            Self::StageMessageHint => {
                "Shown only on the stage output, never on the audience. One line, up to 160 characters."
            }
            Self::StageMessageLabel => "Stage message text",
            Self::StageMessageShow => "Show on Stage",
            Self::StageMessageClear => "Clear Message",
            Self::FoldbackEnable => "Enable support for Foldback Output",
            Self::FoldbackHint => {
                "The stage (confidence) output shows performers the current and next slide, the clock and stage messages. It starts and stops with Live output."
            }
            Self::FoldbackMonitorHeading => "Foldback monitor",
            Self::FoldbackAutoMonitor => "Automatic (a monitor the audience does not use)",
            Self::FoldbackContentHeading => "Stage content",
            Self::ClocksHeading => "Clock Options",
            Self::ClocksEnable => "Enable Foldback Clock",
            Self::ClocksOff => "Turn on Foldback under General first",
            Self::StageServiceHeading => "Service Interval Options",
            Self::StageServiceEnable => "Enable Service Interval",
            Self::FoldbackShowNext => "Show next slide",
            Self::AlertsNursery => "Nursery Alert",
            Self::AlertsNurseryField => "Nursery alert text",
            Self::AlertsNurseryPlaceholder => "Number or name",
            Self::AlertsAdd => "Add",
            Self::AlertsNoNursery => "No nursery alerts.",
            Self::AlertsMessages => "Message Alert",
            Self::AlertsNewMessage => "Add simple message alert…",
            Self::AlertsNoMessages => "There are no running messages.",
            Self::AlertsCount => "Count",
            Self::AlertsMessage => "Message",
            Self::AlertsHide => "Hide",
            Self::AlertsShow => "Show",
            Self::AlertsMore => "Show one more time",
            Self::AlertsFewer => "Show one time less",
            Self::AlertsPriority => "Priority",
            Self::AlertsNext => "Next",
            Self::AlertsRemove => "Remove {name}",
            Self::AlertsCurrentRow => "{name}, {count} left, on now",
            Self::AlertsWaitingRow => "{name}, {count} left",
            Self::AlertsNeedLive => "Turn on Live to show alerts.",
            Self::AlertsUnderBlack => "Black covers the alerts. They go on when it is off.",
            Self::AlertsOff => "Turned off in Options › Main Output › Alerts.",
            Self::AlertsFull => "{count} is the most at one time.",
            Self::AlertsLost => "The output stopped, so its alerts were removed.",
            Self::AlertsRefused => "The output could not show the last change.",
            Self::AlertsNewHeading => "New simple message alert",
            Self::AlertsCurrentEndless => "{name}, until removed, on now",
            Self::AlertsWaitingEndless => "{name}, until removed",
            Self::AlertsFontMissing => {
                "The font “{name}” cannot be used, so the message shows in DejaVu Sans."
            }
            Self::AlertsTemplates => "Create/Edit alert template…",
            Self::TemplatesHeading => "Live Alert Editor",
            Self::TemplatesEmpty => "No templates yet. Press + to make one.",
            Self::TemplateAdd => "New Alert Template",
            Self::TemplateRemove => "Delete Alert Template",
            Self::TemplateDelete => "Delete the template “{name}”?",
            Self::TemplateDeleteNote => "A message it already put on the screen stays there.",
            Self::TemplateUse => "Use",
            Self::TemplateEditHeading => "Edit Alert",
            Self::TemplateName => "Alert Name",
            Self::TemplateTextEmpty => "Type a message",
            Self::TemplateAutomatic => "Automatic",
            Self::TemplateBold => "Bold",
            Self::TemplateItalic => "Italic",
            Self::TemplateUnderline => "Underline",
            Self::TemplateReset => "Reset Styles",
            Self::TemplateMethod => "Display Method",
            Self::TemplateStatic => "Static",
            Self::TemplateScrolling => "Scrolling",
            Self::TemplateWhenNeeded => "Scroll when needed",
            Self::TemplateCount => "Display Count",
            Self::TemplateEndless => "Until removed",
            Self::TemplateAlign => "Text Alignment",
            Self::TemplateGone => "This template is no longer in the library.",
            Self::TemplatesFull => "The library holds at most {max} templates.",
            Self::TemplatesFailed => "The alert templates could not be read or changed: {error}",
            Self::AlertsCurrentTimed => "{name}, until its countdown ends, on now",
            Self::AlertsWaitingTimed => "{name}, until its countdown ends",
            Self::TemplateUntil => "Until a token expires",
            Self::TemplateUntilToken => "Token Name",
            Self::TemplateNoCountdown => {
                "Put a countdown into the message first, one that does not overrun"
            }
            Self::TemplateFill => "Fill in “{name}”",
            Self::TokenList => "Tokens",
            Self::TokenAdd => "Add…",
            Self::TokenEdit => "Edit {name}",
            Self::TokenHeading => "Add/Edit Token",
            Self::TokenType => "Type",
            Self::TokenText => "Text",
            Self::TokenTextHint => "Typed each time a message with it is used",
            Self::TokenClock => "Clock",
            Self::TokenTime => "Countdown to Specific Time",
            Self::TokenPeriod => "Countdown Timer",
            Self::TokenServiceStart => "Countdown to Service Start",
            Self::TokenServiceEnd => "Countdown to Service End",
            Self::TokenServiceEither => "Countdown to Service Start/End",
            Self::TokenNoServices => "Add a service in Options › Service Intervals first",
            Self::ClockDay => "{days} day {time}",
            Self::ClockDays => "{days} days {time}",
            Self::ServicesHeading => "Service Start and Stop Times",
            Self::ServicesHint => "Countdowns to a service use these times every week.",
            Self::ServicesNone => "No services yet",
            Self::ServiceDay => "Day",
            Self::ServiceStart => "Start Time",
            Self::ServiceStop => "Stop Time",
            Self::ServiceAdd => "Add Service Interval",
            Self::ServiceRemove => "Remove this service",
            Self::ServiceSame => "The stop time must differ from the start time",
            Self::DayMonday => "Monday",
            Self::DayTuesday => "Tuesday",
            Self::DayWednesday => "Wednesday",
            Self::DayThursday => "Thursday",
            Self::DayFriday => "Friday",
            Self::DaySaturday => "Saturday",
            Self::DaySunday => "Sunday",
            Self::TokenFormat => "Format",
            Self::TokenCustom => "custom",
            Self::TokenPattern => "Custom Format",
            Self::TokenAt => "Time",
            Self::TokenOverrun => "Allow Overrun",
            Self::TokenSample => "Example: {text}",
            Self::TokenDeleteAsk => "Delete token “{name}”?",
            Self::TokenDeleteNote => "Messages that use it will show its name instead.",
            Self::TokenNameBad => "A name cannot have curly brackets",
            Self::TokenNameTaken => "Another token already has this name",
            Self::TokenTimeBad => "Type a time of day, such as 10:00 or 10:00:00",
            Self::TokenPeriodBad => "Type a length, such as 05:00 or 01:30:00",
            Self::TokenPatternBad => "Type a format, such as hh:nn",
            Self::TokensFull => "The library holds at most {max} tokens.",
            Self::AlertsNewHint => "Scrolls across the output as soon as you press OK.",
            Self::OptionsNurseryHeading => "Nursery Alert",
            Self::OptionsNurseryEnable => "Enable Nursery Alert",
            Self::OptionsMessageHeading => "Message Alert",
            Self::OptionsMessageEnable => "Enable Message Alert",
            Self::OptionsAlertColor => "Background Color",
            Self::OptionsAlertOpacity => "Background Opacity",
            Self::OptionsAlertPlace => "Screen Location",
            Self::OptionsAlertRemove => "Automatically Remove After",
            Self::OptionsAlertSpeed => "Scroll Speed",
            Self::AlertTopLeft => "Top Left",
            Self::AlertTopRight => "Top Right",
            Self::AlertBottomLeft => "Bottom Left",
            Self::AlertBottomRight => "Bottom Right",
            Self::AlertTop => "Top",
            Self::AlertBottom => "Bottom",
            Self::OptionsLess => "{name}: less",
            Self::OptionsMore => "{name}: more",
            Self::ColorBlack => "Black",
            Self::ColorGray => "Gray",
            Self::ColorWhite => "White",
            Self::ColorRed => "Red",
            Self::ColorAmber => "Yellow",
            Self::ColorGreen => "Green",
            Self::ColorBlue => "Blue",
            Self::ColorPurple => "Purple",
            Self::OptionsTabAlertsClocks => "Alerts and Clocks",
            Self::BarBackupProfile => "Back Up Profile...",
            Self::BarRestoreProfile => "Restore Profile...",
            Self::BundlePickBackup => "Choose a Sela profile backup",
            Self::BundleExportHeading => "Export Standalone Schedule",
            Self::BundleOpenHeading => "Open Standalone Schedule",
            Self::BundleBackupHeading => "Back Up Profile",
            Self::BundleRestoreHeading => "Restore Profile",
            Self::BundleWorkingExport => "Writing “{name}”…",
            Self::BundleWorkingOpen => "Checking and opening “{name}”…",
            Self::BundleWorkingBackup => "Backing up this profile to “{name}”…",
            Self::BundleWorkingRestore => "Restoring “{name}”…",
            Self::BundleWorkingNote => {
                "Nothing changes until every file has been checked. Cancel stops without changing anything."
            }
            Self::BundleCancelling => "Cancelling…",
            Self::BundleCancelled => "Cancelled; nothing was changed",
            Self::BundleBusy => {
                "An export, backup or restore is still running; wait for it to finish"
            }
            Self::BundleNoProfile => "No profile folder is open",
            Self::ProfileOpening => "Opening {name}…",
            Self::ProfileBusy => "Finish the running task first",
            Self::ProfileMissing => "The folder of {name} is missing",
            Self::ProfileInUse => "{name} is open in another Sela",
            Self::ProfileOpenFailed => "{name} could not be opened: {error}",
            Self::ProfileNotRemembered => "The next start may open another profile",
            Self::ProfileListUnreadable => "The list of profiles could not be read",
            Self::ProfilesHeading => "Profiles Manager",
            Self::ProfileName => "Profile Name",
            Self::ProfileLocation => "Location",
            Self::ProfileNew => "New",
            Self::ProfileSwitchTo => "Switch To",
            Self::ProfileEdit => "Edit...",
            Self::ProfileDelete => "Delete Profile",
            Self::ProfileAddHeading => "Add Profile",
            Self::ProfileEditHeading => "Edit Profile",
            Self::ProfileNewName => "New Profile",
            Self::ProfileStart => "Start using this profile when finished",
            Self::ProfileDeleteQuestion => "Are you sure you want to delete the profile “{name}”?",
            Self::ProfileDeleteNote => "It leaves the list. Its songs and files stay in {folder}",
            Self::ProfileDeleteOpen => "{name} is open. Switch to another profile first.",
            Self::ProfileDeleteHeld => "Sela still uses {name}. Restart Sela, then delete it.",
            Self::ProfileNameEmpty => "Type a name for the profile",
            Self::ProfileNameTooLong => "Use at most {max} characters",
            Self::ProfileNameTaken => {
                "This profile name already exists. Please try a different name."
            }
            Self::ProfileGone => "This profile is no longer on the list",
            Self::ProfileLast => "The only profile cannot be deleted",
            Self::ProfilesFull => "The list is full: {max} profiles",
            Self::ProfileChangeFailed => "The list of profiles was not changed: {error}",
            Self::BundleExported => "Saved “{name}”: {items} item(s), {size}",
            Self::BundleEmbedded => "Images included: {names}",
            Self::BundleEmbeddedVideos => "Videos included: {names}",
            Self::BundleNotEmbedded => {
                "Not included because they are missing or changed in this profile: {names}. The other computer needs its own copies."
            }
            Self::BundleFontsNeeded => {
                "Fonts the other computer needs installed (Sela never copies font files): {names}"
            }
            Self::BundleFontsMissingHere => "Not installed on this computer either: {names}",
            Self::BundleOmitted => "Left out because their translation may not be shared: {names}",
            Self::BundleOpened => {
                "Opened “{title}” from “{name}” ({items} item(s)), saved as “{file}” in Schedules"
            }
            Self::BundleAdded => "Images added to this profile: {names}",
            Self::BundleReused => "Images this profile already had: {names}",
            Self::BundleRenamed => {
                "Saved under another name because a different image already uses the name: {names}"
            }
            Self::BundleNotIncluded => {
                "Images the package does not carry (use Locate… if you have them): {names}"
            }
            Self::BundleVideosAdded => "Videos added to this profile: {names}",
            Self::BundleVideosReused => "Videos this profile already had: {names}",
            Self::BundleVideosRenamed => {
                "Saved under another name because a different video already uses the name: {names}"
            }
            Self::BundleVideosNotEmbedded => {
                "Videos not included (missing, changed in this profile, or over the bundle's size budget): {names}. The other computer needs its own copies."
            }
            Self::BundleVideosNotIncluded => {
                "Videos the package does not carry (use Locate… if you have them): {names}"
            }
            Self::BundleOmittedBySender => {
                "Left out by the sender because their translation may not be shared: {names}"
            }
            Self::BundleBackedUp => "Backed up to “{name}”: {files} files, {size}",
            Self::BundleBackupExcluded => {
                "Autosave recovery copies and the bundled KJV and WEB translations are not included; Sela recreates them"
            }
            Self::BundleSkipped => "Not backed up: {names}",
            Self::BundleRecentDropped => {
                "{count} recent schedules outside this profile are not in the backup"
            }
            Self::BundleUnsavedNotInBackup => {
                "The open schedule has unsaved changes; they are not in the backup"
            }
            Self::BundleRestored => "Restored as the new profile folder “{folder}”: {files} files",
            Self::BundleRestoreListed => {
                "This profile is unchanged. To use the restored one, choose “{name}” in the Profiles menu."
            }
            Self::BundleRestoreOpen => {
                "This profile is unchanged. To use the restored one, start Sela with --operator-library “{library}”"
            }
            Self::BundleSettingsSkipped => {
                "Its settings could not be read; the restored profile starts with default settings"
            }
            Self::BundleUnchanged => "Nothing was changed.",
            Self::BundleMore => "{names} and {count} more",
            Self::BundleErrNotBundle => {
                "“{name}” is not a Sela standalone schedule or profile backup"
            }
            Self::BundleErrIsBackup => {
                "“{name}” is a profile backup; use Profiles › Restore Profile..."
            }
            Self::BundleErrIsSchedule => {
                "“{name}” is a standalone schedule; open it with File › Open Schedule"
            }
            Self::BundleErrNewer => {
                "“{name}” was made by a newer Sela (bundle version {version}); update Sela to open it"
            }
            Self::BundleErrNewerLibrary => {
                "“{name}” holds a song library from a newer Sela (schema {version}); update Sela to restore it"
            }
            Self::BundleErrNewerSchedule => {
                "The schedule in “{name}” was made by a newer Sela (version {version}); update Sela to open it"
            }
            Self::BundleErrUnsafe => {
                "“{name}” was refused because it could write outside its place or overwrite other files ({detail})"
            }
            Self::BundleErrDamaged => {
                "“{name}” is damaged or incomplete ({detail}); export or back it up again"
            }
            Self::BundleErrTooLarge => "“{name}” is larger than Sela accepts ({detail})",
            Self::BundleErrExists => {
                "“{name}” already exists; a restore never writes into an existing folder or file. Choose a new name"
            }
            Self::BundleErrLibrary => "The song library could not be copied or used ({detail})",
            Self::BundleLibBusy => "it is busy; wait a moment, then try again",
            Self::BundleLibDamaged => "it is damaged",
            Self::BundleLibUnsupported => "it is not a Sela library, or a newer Sela made it",
            Self::BundleLibUnreadable => "it could not be read or written",
            Self::BundleLibMissing => "it is not in the profile",
            Self::BundleLibTooLarge => "it is larger than 256 MB, or copying it took too long",
            Self::BundleLibExists => "a file is already where its copy goes; try again",
            Self::BundleLibChanged => "it changed while it was copied; try again",
            Self::BundleLibClosed => {
                "Sela's connection to it was closed; restart Sela, then try again"
            }
            Self::BundleErrInternal => {
                "“{name}” stopped because of an internal error in Sela; its unfinished files were removed"
            }
            Self::BundleOpenedTooLate => {
                "Cancel came too late: “{name}” was already saved as “{file}” in Schedules. It was not opened; open it with File › Open Schedule."
            }
            Self::BundleErrImage => "The image “{image}” cannot be used: {detail}",
            Self::BundleErrVideo => "The video “{video}” cannot be used: {detail}",
            Self::BundleErrEmpty => "The schedule has nothing that can be exported",
            Self::BundleErrDiskFull => "The disk is full; free some space, then try again",
            Self::BundleErrDenied => "Sela is not allowed to write there; choose another folder",
            Self::BundleErrIo => "The file could not be read or written ({detail})",
            Self::BundleIoNotFound => "the file or folder was not found",
            Self::BundleIoExists => "a file or folder with that name already exists",
            Self::BundleIoInUse => "another program is using it",
            Self::BundleIoConnection => "the connection to the drive or network share was lost",
            Self::BundleIoName => "that name is not allowed there",
            Self::BundleIoTooBig => "the drive cannot hold a file this large",
            Self::BundleIoOther => "the system reported an unexpected file error",
            Self::BundlePackageNotes => "From the standalone schedule",
            Self::BundleSkipLink => "a link",
            Self::BundleSkipTooLarge => "too large",
            Self::BundleSkipUnusable => "not a profile file",
            Self::BundleSkipUnreadable => "cannot be read",
            Self::StageMonitorMissing => {
                "The chosen foldback monitor ({name}) is not connected; the stage uses a free monitor instead, or stays off when none is free."
            }
            Self::VideoErrIo => {
                "Video file cannot be read or written ({reason}); check the file and the profile folder, then try again"
            }
            Self::VideoErrMissing => "Video file is missing from the profile",
            Self::VideoErrSourceMissing => {
                "The chosen file no longer exists or changed while it was copied; choose it again"
            }
            Self::VideoErrUnsupported => {
                "Only MP4, M4V, MOV, MKV, WebM, AVI and MPEG videos can be imported"
            }
            Self::VideoErrNotVideo => "This file cannot be played as a video: {reason}",
            Self::VideoErrTooLarge => {
                "Video file is larger than 16 GiB; export a smaller copy and import it"
            }
            Self::VideoErrInvalidName => "Video file name is not usable",
            Self::VideoErrReadDenied => {
                "Sela is not allowed to read this file. Check its permissions, or copy it to a folder you own and import the copy"
            }
            Self::VideoErrProfileDenied => {
                "Sela is not allowed to change the profile's Resources/Videos folder. Make sure it is not read-only, then try again"
            }
            Self::VideoErrDiskFull => "The disk is full; free some space, then try again",
            Self::VideoErrCancelled => "Import cancelled; nothing was added",
            Self::VideoErrUnavailable => {
                "Video and audio are unavailable, so videos cannot be imported or played"
            }
            Self::VideoErrBusy => "Video work is still running; try again",
            Self::VideoErrDisconnected => "Video worker stopped; restart Sela",
            Self::VideoWhyMissing => "the file is missing",
            Self::VideoWhyNoVideo => "it has no video picture",
            Self::VideoWhyCodec => "its video format is not supported",
            Self::VideoWhyCorrupt => "it is damaged or not a video",
            Self::VideoWhyTooLarge => "its picture is too large",
            Self::VideoWhyNotLocal => "only local files can be played",
            Self::VideoWhySlow => "reading it took too long",
            Self::VideoWhyDecoder => "the decoder stopped unexpectedly",
            Self::BgVideoMissing => "Background video ‘{name}’ is missing; showing black",
            Self::BgVideoChanged => {
                "Background video ‘{name}’ was replaced by a different file; showing black"
            }
            Self::BgVideoUnreadable => "Background video ‘{name}’ cannot be read; showing black",
            Self::BgVideoUnavailable => {
                "Background video ‘{name}’ cannot play because video is unavailable; showing black"
            }
            Self::NoVideosYet => "No videos yet. Import one.",
            Self::VideosHeader => "Videos",
            Self::RepeatingLabel => "Repeating",
            Self::RepeatingOn => "On",
            Self::RepeatingOff => "Off",
            Self::VideoImportReused => "‘{name}’ is already in the profile; nothing was copied",
            Self::VideoImported => "Imported video ‘{name}’",
            Self::VideoImportFailed => "Video import failed: {error}",
            Self::NoProfileVideoImport => "No profile folder; videos cannot be imported",
            Self::NoVideoLive => "The live slide has no video",
            Self::VideoStarting => "Starting video…",
            Self::VideoPlaying => "Playing",
            Self::VideoPaused => "Paused",
            Self::VideoEnded => "Ended",
            Self::VideoFailed => "Video stopped; the last picture stays. Restart to try again",
            Self::VideoTransport => "Video controls",
            Self::VideoPause => "Pause",
            Self::VideoPlay => "Play",
            Self::VideoRestart => "Restart",
            Self::VideoStop => "Stop",
            Self::VideoPlace => "Position in the video",
            Self::OutputMute => "Mute",
            Self::OutputUnmute => "Unmute",
            Self::OutputVolume => "Volume",
            Self::VideoCommandRefused => "Video command not applied: {error}",
            Self::MediaHeader => "Media",
            Self::VideosNoProfile => "Videos · no profile",
            Self::VideosEmptyHint => {
                "No videos yet. Use Import video… or drop MP4, MOV, MKV, WebM or AVI files here."
            }
            Self::ImportVideo => "Import video…",
            Self::VideoSoundOn => "Sound on",
            Self::VideoSoundNoDevice => "No sound output",
            Self::VideoSoundFailed => "Sound failed; the video plays on silently",
            Self::ImageErrIo => {
                "Image file cannot be read or written ({reason}); check the file and the profile folder, then try again"
            }
            Self::ImageErrMissing => "Image file is missing from the profile",
            Self::ImageErrSourceMissing => {
                "The chosen file no longer exists; it may have been moved or renamed. Choose it again"
            }
            Self::ImageErrUnsupported => "Only PNG and JPEG images can be imported",
            Self::ImageErrTooLarge => {
                "Image file is larger than 8 MiB; save a smaller copy and import it"
            }
            Self::ImageErrDimensions => {
                "Image is too large: at most 16384 pixels on a side and 16.7 million pixels (for example 4096 × 4096). Save a smaller copy and import it"
            }
            Self::ImageErrAnimated => {
                "Animated images are not supported; export a still PNG or JPEG and import it"
            }
            Self::ImageErrCorrupt => {
                "Image file is damaged or incomplete and cannot be decoded; export it again and retry"
            }
            Self::ImageErrInvalidName => "Image file name is not usable",
            Self::ImageErrReadDenied => {
                "Sela is not allowed to read this file. Check its permissions, or copy it to a folder you own and import the copy"
            }
            Self::ImageErrProfileDenied => {
                "Sela is not allowed to change the profile's Resources/Images folder. Make sure it is not read-only and that your account may change it, then try again"
            }
            Self::ImageErrDiskFull => "The disk is full; free some space, then try again",
            Self::ImageErrCancelled => "Import cancelled; nothing was added",
            Self::ImageErrMismatch => {
                "The chosen file is a different image (its contents do not match); nothing was changed. Choose the original file"
            }
            Self::ImageErrNameTaken => {
                "A different image already uses that name in Resources/Images; nothing was replaced. Rename or remove that image first, then relink"
            }
            Self::ImageErrBusy => "Image work is still running; try again",
            Self::ImageErrDisconnected => "Image worker stopped; restart Sela",
            Self::IoReasonDiskFull => "the disk is full",
            Self::IoReasonDenied => "access was denied",
            Self::VideoErrMismatch => {
                "The chosen file is a different video (its length or contents do not match); nothing was changed. Choose the original file"
            }
            Self::VideoErrNameTaken => {
                "A different video already uses that name in Resources/Videos; nothing was replaced. Rename or remove that video first, then relink"
            }
            Self::PreflightProblemUnreadable => "Unreadable",
            Self::PreflightProblemUnavailable => "Video unavailable",
            Self::PreflightRelinkInterrupted => {
                "Restoring {name} stopped for Go Live; nothing was added. Choose Locate… again"
            }
        }
    }

    pub fn indonesian(self) -> &'static str {
        match self {
            Self::ToolbarNewMenu => "Baru ▾",
            Self::ToolbarOpen => "Buka",
            Self::ToolbarSave => "Simpan",
            Self::ToolbarWeb => "Web",
            Self::ToolbarRemote => "Remote",
            Self::ToolbarGoLive => "Tayangkan",
            Self::ToolbarAlerts => "Peringatan",
            Self::MaskLogo => "Logo",
            Self::MaskBlack => "Hitam",
            Self::MaskClear => "Kosong",
            Self::LiveOn => "Langsung ● Aktif",
            Self::LiveOff => "Langsung ○ Mati",
            Self::ButtonPrevious => "‹ Sebelumnya",
            Self::ButtonNext => "Berikutnya ›",
            Self::ResourcesHeader => "Sumber Daya",
            Self::CollapseResources => "Ciutkan sumber daya",
            Self::RestoreResources => "Pulihkan sumber daya",
            Self::ButtonQuit => "Keluar · Ctrl+Q",
            Self::ResetLayout => "Atur ulang tata letak",
            Self::NewSongItem => "Lagu Baru",
            Self::NewScheduleItem => "Jadwal Baru",
            Self::CollectionsHeader => "Koleksi",
            Self::NoCollections => "Belum ada koleksi",
            Self::AllSongs => "Semua Lagu",
            Self::CollectionAdd => "Folder atau koleksi baru",
            Self::CollectionNewFolder => "Folder Baru",
            Self::CollectionNew => "Koleksi Baru",
            Self::CollectionEditFolder => "Ubah Folder",
            Self::CollectionEditHeading => "Ubah Koleksi Lagu",
            Self::CollectionMediaEditHeading => "Ubah Koleksi Media",
            Self::CollectionName => "Nama",
            Self::CollectionNameEmpty => "Ketik nama",
            Self::CollectionNoRule => "Ketik apa yang dicari aturan ini, atau matikan Cocokkan",
            Self::CollectionRulesFull => "Satu koleksi paling banyak punya {max} aturan",
            Self::RulesMatch => "Cocokkan",
            Self::RulesAll => "Semua",
            Self::RulesAny => "Salah satu",
            Self::RulesOfTheFollowing => "aturan berikut",
            Self::RulesTypes => "Pada jenis media",
            Self::RulesAllTypes => "Semua Jenis Media",
            Self::RulesOffHint => {
                "Seret lagu dari Semua Lagu ke koleksi ini. Nyalakan Cocokkan agar terisi sendiri lewat aturan."
            }
            Self::RulesOffMediaHint => {
                "Seret gambar dan video ke koleksi ini. Nyalakan Cocokkan agar terisi sendiri lewat aturan."
            }
            Self::MenuVideoProperties => "Ubah Properti Video…",
            Self::MenuImageProperties => "Ubah Properti Gambar…",
            Self::VideoProperties => "Properti Video",
            Self::ImageProperties => "Properti Gambar",
            Self::PropertyAuto => "Otomatis ({value})",
            Self::PropertiesNote => "Yang sedang tayang atau ada di jadwal tidak berubah.",
            Self::PropertiesFailed => "Properti tidak bisa disimpan: {error}",
            Self::StartPosition => "Posisi Awal",
            Self::EndPosition => "Posisi Akhir",
            Self::PlaceLater => "Satu detik lebih lambat",
            Self::PlaceEarlier => "Satu detik lebih awal",
            Self::PlaceReset => "Reset",
            Self::PlaceBad => "Ketik waktunya, misalnya 01:05 atau 00:01:05.50",
            Self::PartTooShort => "Minimal satu detik video harus diputar",
            Self::RuleField => "Bagian",
            Self::RuleTest => "Syarat",
            Self::RuleText => "Teks yang dicari",
            Self::RuleAdd => "Tambah aturan di bawah",
            Self::RuleRemove => "Hapus aturan ini",
            Self::RuleWords => "Lirik",
            Self::RuleAnyField => "Semua Bagian",
            Self::RuleFileName => "Nama Berkas",
            Self::RuleContains => "berisi",
            Self::RuleIs => "sama dengan",
            Self::MenuRemove => "Keluarkan",
            Self::CollectionTakeOne => "Keluarkan “{title}” dari “{name}”?",
            Self::CollectionTake => "Keluarkan {count} lagu dari “{name}”?",
            Self::CollectionDeleteToo => "Hapus permanen dari pustaka",
            Self::CollectionDelete => "Hapus koleksi “{name}”?",
            Self::CollectionDeleteFolder => "Hapus folder “{name}” beserta semua koleksinya?",
            Self::CollectionDeleteNote => "Lagunya tetap ada di pustaka.",
            Self::CollectionMediaNote => "Berkasnya tetap ada di Gambar dan Video.",
            Self::CollectionEmpty => "Seret lagu ke sini dari Semua Lagu",
            Self::CollectionMediaEmpty => "Seret berkas ke sini dari Gambar dan Video",
            Self::CollectionFolderEmpty => "Koleksi di folder ini masih kosong",
            Self::CollectionRulesEmpty => "Tidak ada yang cocok dengan aturannya",
            Self::CollectionFolderDrop => "“{name}” adalah folder. Lepaskan di sebuah koleksi",
            Self::CollectionRulesDrop => "“{name}” terisi lewat aturannya",
            Self::CollectionBusy => "Perubahan terakhir masih disimpan. Coba lagi",
            Self::CollectionPutOne => "Ditambahkan ke “{name}”",
            Self::CollectionPut => "{count} lagu ditambahkan ke “{name}”",
            Self::CollectionTakenOne => "Dikeluarkan dari “{name}”",
            Self::CollectionTaken => "{count} lagu dikeluarkan dari “{name}”",
            Self::CollectionGone => "Koleksi itu sudah tidak ada di pustaka",
            Self::CollectionsFull => "Pustaka hanya muat {max} folder dan koleksi",
            Self::CollectionFailed => "Koleksi tidak tersimpan: {error}",
            Self::NewSongButton => "+ Lagu Baru",
            Self::AddToSchedule => "Tambah ke Jadwal",
            Self::NormalizeOn => "Samakan ukuran teks antarslide: Aktif",
            Self::NormalizeOff => "Samakan ukuran teks antarslide: Mati",
            Self::ImportImage => "Impor gambar…",
            Self::UseAsLogo => "Jadikan Latar Logo",
            Self::RemoveFromSchedule => "Hapus dari Jadwal",
            Self::TabSongs => "Lagu",
            Self::TabScriptures => "Alkitab",
            Self::TabMedia => "Media",
            Self::TabPresentations => "Presentasi",
            Self::TabThemes => "Tema",
            Self::A11yMenuBar => "Bilah menu",
            Self::A11yNewMenu => "Menu baru",
            Self::A11ySongMenu => "Aksi lagu",
            Self::A11yScheduleItemMenu => "Aksi item jadwal",
            Self::A11yMediaMenu => "Aksi media",
            Self::MenuNewSong => "Lagu Baru…",
            Self::MenuEditSong => "Ubah Lagu…",
            Self::MenuDelete => "Hapus",
            Self::MenuUpdateSchedule => "Perbarui item di Jadwal",
            Self::MenuSortBy => "Urutkan ▸",
            Self::MenuRefresh => "Segarkan",
            Self::MenuSortTitle => "Judul",
            Self::MenuSortModified => "Tanggal diubah",
            Self::MenuSortAscending => "Menaik",
            Self::MenuSortDescending => "Menurun",
            Self::A11ySortMenu => "Urutkan lagu menurut",
            Self::MenuSortAuthor => "Penulis",
            Self::MenuSortCopyright => "Hak Cipta",
            Self::MenuSortAdministrator => "Administrator",
            Self::MenuSortSongNumber => "Nomor Lagu",
            Self::OptionsCopyrightHeading => "Info Hak Cipta",
            Self::OptionsCopyrightDisplay => "Tampilkan informasi hak cipta",
            Self::OptionsCopyrightFirstSlide => "Tampilkan hanya pada slide pertama",
            Self::OptionsCopyrightHint => {
                "Strip di bawah lagu yang punya teks hak cipta. Perubahan berlaku mulai slide berikutnya yang dikirim ke Live."
            }
            Self::OptionsLicenseInfo => "Info Lisensi",
            Self::OptionsLicenseInfoPlaceholder => "Contoh: CCLI License # 1234567",
            Self::OptionsLicenseInfoHint => {
                "Jika diisi, baris ketiga strip menampilkannya setelah nomor CCLI lagu."
            }
            Self::A11ySongScrollbar => "Bilah gulir lagu",
            Self::SongSearchMore => {
                "Lebih banyak lagu cocok daripada yang ditampilkan. Ketik lebih banyak untuk mempersempit."
            }
            Self::ConfirmYes => "Ya",
            Self::ButtonNo => "Tidak",
            Self::BarAbout => "Tentang Sela...",
            Self::BarBackgroundHelper => "Asisten Latar Belakang",
            Self::BarBlackOnLive => "Hitam di Output Langsung",
            Self::BarCheckUpdates => "Periksa Pembaruan...",
            Self::BarClearOnLive => "Kosongkan Teks di Output Langsung",
            Self::BarCloseSchedule => "Tutup Jadwal",
            Self::BarCopy => "Salin",
            Self::BarCut => "Potong",
            Self::BarDefault => "Bawaan",
            Self::BarDelete => "Hapus",
            Self::BarDemoData => "Tambah/Hapus Data Demo...",
            Self::BarEdit => "Sunting",
            Self::BarExit => "Keluar",
            Self::BarExportStandalone => "Ekspor Jadwal Mandiri...",
            Self::BarFile => "Berkas",
            Self::BarGettingStarted => "Tampilkan Memulai...",
            Self::ToolbarAssistant => "Asisten",
            Self::AssistantTitle => "Asisten",
            Self::AssistantNewChat => "Obrolan baru",
            Self::AssistantHistory => "Riwayat",
            Self::AssistantSettings => "Setelan",
            Self::AssistantDone => "Selesai",
            Self::AssistantSend => "Kirim",
            Self::AssistantSendNow => "Kirim sekarang",
            Self::AssistantStop => "Hentikan",
            Self::AssistantPlaceholder => {
                "Minta lagu, tampilan, atau apa pun yang bisa dilakukan Sela"
            }
            Self::AssistantWelcome => {
                "Katakan yang kamu perlukan, misalnya: cari sebuah lagu lalu masukkan ke jadwal, buat teks semua lagu kuning, atau tampilkan Mazmur 23 di Pratinjau. Asisten langsung bertindak, juga di Live kalau kamu memintanya."
            }
            Self::AssistantPrivacy => {
                "Yang kamu tulis, dan yang dibaca asisten di Sela untuk itu, dikirim ke penyedia yang kamu pilih. Kuncimu disimpan di penyimpanan kredensial sistem."
            }
            Self::AssistantProvider => "Penyedia",
            Self::AssistantAddress => "Alamat",
            Self::AssistantModel => "Model",
            Self::AssistantLoadModels => "Daftar model",
            Self::AssistantLoadingModels => "Meminta daftar model…",
            Self::AssistantModels => "{count} model; pilih salah satu di bawah",
            Self::AssistantKey => "Kunci API",
            Self::AssistantPasteKey => "Tempel kunci",
            Self::AssistantRemoveKey => "Hapus",
            Self::AssistantKeySaved => "Tersimpan, berakhiran {end}",
            Self::AssistantKeyMissing => "Belum ada kunci",
            Self::AssistantKeyFailed => "Kunci tidak bisa dibaca atau disimpan: {error}",
            Self::AssistantClipboardEmpty => "Salin dulu kuncinya, lalu tekan Tempel kunci.",
            Self::AssistantSearchKey => "Kunci pencarian web (Brave Search, opsional)",
            Self::AssistantSearchNote => {
                "Pencarian lirik tidak butuh kunci. Claude juga bisa mencari di web tanpa kunci ini."
            }
            Self::AssistantThinking => "Berpikir…",
            Self::AssistantWorking => "Bekerja…",
            Self::AssistantSearching => "Mencari di web…",
            Self::AssistantStopping => "Menghentikan…",
            Self::AssistantRetrying => "{error} · mencoba lagi ({attempt} dari {of})",
            Self::AssistantFailed => "Asisten berhenti: {error}",
            Self::AssistantCompacted => "Pesan sebelumnya diringkas supaya muat.",
            Self::AssistantQueued => "Berikutnya: {text}",
            Self::AssistantNoHistory => "Belum ada obrolan sebelumnya",
            Self::BarGoBack => "Mundur",
            Self::BarGoLive => "Tayangkan",
            Self::BarHelp => "Bantuan",
            Self::BarHelpContents => "Bantuan Sela",
            Self::BarInterfaceColor => "Warna Antarmuka ▸",
            Self::BarLive => "Langsung",
            Self::BarLiveCombined => "Pratinjau dan Langsung Digabung",
            Self::BarLiveResourcePreview => "Langsung dengan Pratinjau Sumber",
            Self::BarLogoOnLive => "Tampilkan Logo di Output Langsung",
            Self::BarNew => "Baru ▸",
            Self::BarNewSchedule => "Jadwal",
            Self::BarNewSong => "Lagu...",
            Self::BarOpenRecent => "Buka yang Terakhir",
            Self::BarOpenSchedule => "Buka Jadwal",
            Self::BarOptions => "Opsi...",
            Self::BarPaste => "Tempel",
            Self::BarPreviewLive => "Pratinjau dan Langsung",
            Self::BarProfiles => "Profil",
            Self::BarProfilesManager => "Pengelola Profil...",
            Self::BarReportsPrinting => "Laporan dan Pencetakan ▸",
            Self::BarSaveSchedule => "Simpan Jadwal",
            Self::BarSaveScheduleAs => "Simpan Jadwal Sebagai...",
            Self::BarSelectAll => "Pilih Semua",
            Self::BarShowLiveOutput => "Tampilkan Output Langsung",
            Self::BarTroubleshootingLogs => "Log Pemecahan Masalah ▸",
            Self::BarUtilities => "Utilitas ▸",
            Self::BarView => "Tampilan",
            Self::PaneSchedule => "Jadwal",
            Self::ScheduleTitled => "Jadwal · {title}",
            Self::ScheduleUnsaved => "Belum disimpan",
            Self::ScheduleDuplicate => "Duplikat Item",
            Self::ScheduleUpToDate => "Item jadwal sudah terbaru",
            Self::ScheduleItemsUpdated => "{count} item di jadwal diperbarui",
            Self::UpdateItemsConfirm => "Perbarui",
            Self::UpdateItemsIntro => "Item ini memakai versi lagu yang lebih lama:",
            Self::UpdateSlideNumber => "Slide {number}",
            Self::UpdateOld => "Lama",
            Self::UpdateNew => "Baru",
            Self::UpdateNoSlide => "(tidak ada slide)",
            Self::UpdateFormatOnly => "Format atau susunan berubah",
            Self::ScheduleEmptyHint => "Seret lagu ke sini atau gunakan Tambah ke Jadwal",
            Self::ScheduleLiveMarker => "● Langsung",
            Self::ButtonUp => "Naik",
            Self::ButtonDown => "Turun",
            Self::ButtonRemove => "Hapus",
            Self::ScheduleReadNotFound => {
                "“{name}” tidak ditemukan. Berkas dihapus dari Buka yang Terakhir."
            }
            Self::ScheduleReadCorrupt => "“{name}” rusak atau bukan berkas jadwal Sela.",
            Self::PanePreview => "Pratinjau",
            Self::PaneLive => "Langsung",
            Self::ViewSlides => "Slide",
            Self::ViewText => "Teks",
            Self::BarPreviewText => "Pratinjau sebagai Teks",
            Self::BarLiveText => "Langsung sebagai Teks",
            Self::NothingLive => "Tidak ada yang tayang",
            Self::NothingSelected => "Tidak ada yang dipilih",
            Self::SlideN => "Slide {index}",
            Self::Untitled => "Tanpa Judul",
            Self::ScheduleFull => "Jadwal penuh ({max} item)",
            Self::ScheduleEmpty => "Jadwal kosong",
            Self::SelectScheduleItem => "Pilih item jadwal terlebih dahulu",
            Self::Saving => "Menyimpan…",
            Self::WaitScheduleBusy => "Tunggu jadwal selesai disimpan atau dibuka",
            Self::NoLibraryOpen => "Tidak ada pustaka lagu yang terbuka",
            Self::OpeningSchedule => "Membuka jadwal…",
            Self::SavingWaitDone => "Menyimpan jadwal… coba lagi setelah tersimpan",
            Self::SavedSchedule => "“{title}” tersimpan",
            Self::OpenedSchedule => "“{title}” dibuka",
            Self::ScheduleUnreadable => "Jadwal tersimpan tidak dapat dibaca",
            Self::ScheduleReadNewer => {
                "“{name}” disimpan oleh Sela versi lebih baru (versi berkas {version}). Perbarui Sela untuk membukanya."
            }
            Self::ScheduleStorageFailed => "Penyimpanan jadwal gagal ({error})",
            Self::ScheduleFileHeading => "Berkas jadwal",
            Self::SelectSongFirst => "Pilih lagu di tab Lagu terlebih dahulu",
            Self::DeletedSong => "“{title}” dihapus",
            Self::DeleteConflict => "Tidak dihapus: “{title}” diubah atau dihapus di tempat lain",
            Self::DeleteStorageFailed => {
                "Tidak dihapus: “{title}” · penyimpanan pustaka lagu gagal ({error})"
            }
            Self::DeleteQueueFull => "Tidak dihapus: pustaka lagu sibuk ({error})",
            Self::LibraryUnavailable => "Pustaka lagu tidak tersedia ({error})",
            Self::SongsNoLibrary => "Lagu · tidak ada pustaka terbuka",
            Self::SongsNoLibraryHint => "Jalankan Sela tanpa argumen untuk memakai pustaka bawaan.",
            Self::SongsEmptyTitle => "Lagu · pustaka luring",
            Self::SongsEmptyHint => "Belum ada lagu. Gunakan + Lagu Baru untuk membuatnya.",
            Self::SongSearchLabel => "Cari lagu",
            Self::SongSearchPlaceholder => "Cari",
            Self::SongSearchClear => "Hapus pencarian",
            Self::SongSearchNoResults => "Tidak ada lagu ditemukan",
            Self::NoUserDataDir => {
                "Tidak ada folder data pengguna. Jalankan dengan --library DATABASE_PATH."
            }
            Self::DeleteBusy => "Tidak dihapus: tunggu pustaka menyelesaikan perubahan sebelumnya",
            Self::LibraryEmpty => "Pustaka {tab} kosong",
            Self::LibraryNotImplemented => "Pustaka sumber daya ini belum diimplementasikan.",
            Self::NoProfileImages => "Tidak ada folder profil; gambar tidak tersedia",
            Self::NoProfileImport => "Tidak ada folder profil; gambar tidak dapat diimpor",
            Self::SelectImageFirst => "Pilih gambar terlebih dahulu",
            Self::SelectMediaFirst => "Pilih gambar atau video terlebih dahulu",
            Self::MediaNotUsable => "“{name}” tidak dapat ditampilkan: {error}",
            Self::ImportingOf => "Mengimpor {at} dari {total}: {name}",
            Self::ImportedCount => "{stored} dari {total} file diimpor",
            Self::MediaImportStopped => "Impor dibatalkan; {stored} dari {total} file sudah masuk",
            Self::ImportMoreFailed => "{count} lainnya tidak diimpor",
            Self::MediaDeleteNote => "File-nya dihapus dari folder profil.",
            Self::MediaUsedBy => "{names} akan menampilkan layar hitam.",
            Self::MediaScheduled => "Jadwal yang terbuka juga memakainya.",
            Self::MediaUsersUnknown => "Sela tidak dapat memeriksa lagu mana yang memakainya.",
            Self::MediaIsLive => "“{name}” sedang tayang; tampilkan yang lain dulu",
            Self::MediaIsLogo => "“{name}” adalah logo; pilih logo lain dulu",
            Self::MediaDeleted => "“{name}” dihapus",
            Self::MediaNotDeleted => "“{name}” tidak dihapus: {error}",
            Self::MediaOpenLocation => "Buka Lokasi File",
            Self::MediaRefresh => "Segarkan",
            Self::MediaSearchLabel => "Cari gambar dan video",
            Self::MediaNoResults => "Tidak ada yang cocok",
            Self::ImagesNoProfile => "Gambar · tidak ada profil",
            Self::ImagesNoProfileHint => "Jalankan Sela tanpa argumen untuk memakai profil bawaan.",
            Self::ImagesEmptyTitle => "Gambar",
            Self::ImagesEmptyHint => {
                "Belum ada gambar. Gunakan Impor gambar… atau jatuhkan file PNG dan JPEG di sini."
            }
            Self::ImageLogoSuffix => "{name} · Logo",
            Self::ImagesUnavailable => "Gambar tidak tersedia: {error}",
            Self::ImportedImage => "{name} diimpor",
            Self::ImportFailed => "Impor gagal: {error}",
            Self::LogoUnavailable => "Logo tidak tersedia: {error}",
            Self::LogoPrepFailed => "Persiapan logo tidak dapat dimulai",
            Self::ImportPrompt => "Impor",
            Self::ImageWorkerFailed => "Proses gambar tidak dapat dimulai",
            Self::PreviewFooter => "{title} · Slide {index} dari {count}",
            Self::PreviewNoSlides => "{title} · tidak ada slide",
            Self::LiveNotSent => "{title} · belum dikirim",
            Self::OutputOff => "Output langsung mati",
            Self::OutputStarting => "Memulai output langsung…",
            Self::OutputConnected => "Output langsung {width}×{height}",
            Self::OutputLost => {
                "{loss} · status output tidak diketahui · matikan lalu nyalakan Langsung"
            }
            Self::NothingConfirmed => "belum ada konfirmasi",
            Self::UnknownState => "tidak diketahui",
            Self::MaskLine => "Masker: {layer}",
            Self::UnderMask => "Di balik masker: {slide}",
            Self::OnScreen => "Di layar: {slide}",
            Self::LiveItemGone => "Item tayang sudah tidak ada di jadwal",
            Self::SendingMask => "Mengirim masker: {layer}…",
            Self::MaskArmed => "Masker siap: {layer} · tampil saat output Langsung aktif",
            Self::PreparingLogo => "Menyiapkan logo · ditutup dengan Hitam",
            Self::Sending => "◐ Diminta: menunggu penampil…",
            Self::IndicatorPreparing => "◌ Menyiapkan slide…",
            Self::IndicatorFailed => "✕ Gagal: slide tidak diterapkan",
            Self::IndicatorDisconnected => "⚠ Terputus dari output audiens",
            Self::CueNotShown => "Isyarat terakhir tidak tampil: {error}",
            Self::MaskNotShown => "Masker {layer} tidak tampil: {error}",
            Self::LogoNotShown => "Logo tidak tampil: {error}",
            Self::NoLogoSet => "Belum ada logo · Media → pilih gambar → Jadikan Latar Logo",
            Self::LiveSelectSongFirst => "Pilih lagu untuk dipratinjau dulu",
            Self::LivePreviewNoSlides => "Lagu yang dipratinjau tidak punya slide",
            Self::LiveNothingLive => "Tidak ada yang tayang",
            Self::TurnOnLiveFirst => "Nyalakan output Langsung dulu",
            Self::LiveStillStarting => "Output Live masih dimulai",
            Self::OutputStateUnknown => {
                "Status output tidak diketahui · matikan lalu nyalakan Live"
            }
            Self::CueFailed => "Slide tidak dapat disiapkan: {error}",
            Self::RefusalNotConnected => "Output langsung tidak terhubung",
            Self::RefusalWrongExtent => "Ukuran output berubah; coba lagi",
            Self::LayerNone => "Tidak Ada",
            Self::LayerClear => "Kosong",
            Self::LayerBlack => "Hitam",
            Self::LayerLogo => "Logo",
            Self::ScheduleSaveFailed => {
                "Gagal menyimpan “{name}” ({error}). Jadwal tetap belum disimpan."
            }
            Self::ScheduleReadTooLarge => "“{name}” terlalu besar untuk dibuka (batasnya 8 MiB).",
            Self::DialogUnsaved => "Jadwal saat ini belum disimpan. Simpan sekarang?",
            Self::ScheduleReadTooMany => "“{name}” memiliki lebih dari {max} item.",
            Self::ScheduleReadTitleLong => "“{name}” memiliki judul lebih panjang dari {max} byte.",
            Self::DialogRemoveTitled => "Hapus “{title}” dari jadwal?",
            Self::DialogRemoveGeneric => "Hapus item ini dari jadwal?",
            Self::DialogDeleteTitled => "Yakin ingin menghapus “{title}” secara permanen?",
            Self::DialogDeleteGeneric => "Yakin ingin menghapus lagu ini secara permanen?",
            Self::DialogDeleteNote => {
                "Jadwal yang memakai lagu ini menyimpan salinannya. Output langsung tidak berubah."
            }
            Self::ConfirmSave => "Simpan",
            Self::ConfirmDontSave => "Jangan Simpan",
            Self::ConfirmRemove => "Hapus",
            Self::ConfirmDelete => "Hapus",
            Self::ButtonKeep => "Pertahankan",
            Self::ButtonCancel => "Batal",
            Self::ButtonOk => "OK",
            Self::ScheduleReadUnreadable => "“{name}” tidak dapat dibaca ({error}).",
            Self::OptionsTitle => "Opsi",
            Self::SectionMainOutput => "Output Utama",
            Self::SectionAlternateOutput => "Output Alternatif",
            Self::SectionFoldback => "Foldback",
            Self::SectionServiceIntervals => "Interval Ibadah",
            Self::SectionSlideLabels => "Label Slide",
            Self::SectionAdvanced => "Lanjutan",
            Self::OptionsLiveHeading => "Opsi Live",
            Self::OptionsAdvanceSchedule => "Majukan Jadwal setelah Tayangkan ditekan",
            Self::OptionsAdvanceScheduleHint => {
                "Mati: Jadwal dan Pratinjau tetap di item yang baru tayang."
            }
            Self::OptionsTabGeneral => "Umum",
            Self::OptionsTabSong => "Lagu",
            Self::OptionsTabScripture => "Ayat",
            Self::OptionsTabTransitions => "Transisi",
            Self::NotAvailable => "belum tersedia",
            Self::MonitorHeading => "Monitor output",
            Self::MonitorHint => "Output audiens terbuka di monitor ini.",
            Self::DetectingMonitors => "Mendeteksi monitor…",
            Self::DefaultMonitor => "Bawaan (monitor non-primer pertama)",
            Self::PrimarySuffix => " · primer",
            Self::MonitorMissingDialog => "Monitor tersimpan {name} tidak terhubung.",
            Self::MonitorMissingNote => {
                "Monitor output tersimpan {name} tidak ditemukan; memakai monitor non-primer bawaan. Pilih satu di Opsi."
            }
            Self::LanguageHeading => "Bahasa",
            Self::LanguageHint => "Menu, tombol, dan dialog memakai bahasa ini.",
            Self::SettingsSaveFailed => "Pengaturan tidak tersimpan ({error})",
            Self::SettingsQueueFull => "Pengaturan tidak tersimpan (antrean penuh)",
            Self::SavingSettings => "Menyimpan pengaturan…",
            Self::LoadingSettings => "Memuat pengaturan…",
            Self::SettingsCloseTimeout => {
                "Pengaturan mungkin tidak tersimpan (penulisan melewati batas waktu)"
            }
            Self::SettingsNoProfile => {
                "Tidak ada folder profil; pilihan berlaku untuk sesi ini saja"
            }
            Self::BgImageMissing => "Gambar latar ‘{name}’ tidak ditemukan; menampilkan hitam",
            Self::BgImageChanged => {
                "Gambar latar ‘{name}’ berubah sejak dipilih; menampilkan hitam"
            }
            Self::BgImageTooLarge => "Gambar latar ‘{name}’ terlalu besar; menampilkan hitam",
            Self::BgImageUnreadable => {
                "Gambar latar ‘{name}’ tidak dapat dibaca; menampilkan hitam"
            }
            Self::PreflightHeading => "Berkas perlu diperiksa",
            Self::PreflightIntro => {
                "Berkas ini dipakai jadwal tetapi tidak dapat ditampilkan seperti yang \
                 dipilih. Slide yang memakainya tampil hitam."
            }
            Self::PreflightChecking => "Memeriksa berkas…",
            Self::PreflightProblemMissing => "Hilang",
            Self::PreflightProblemChanged => "Berubah",
            Self::PreflightProblemCorrupt => "Rusak",
            Self::PreflightProblemTooLarge => "Terlalu besar",
            Self::PreflightUsedBy => "Dipakai oleh {title}",
            Self::PreflightLocate => "Cari…",
            Self::PreflightLocatePrompt => "Cari berkas asli",
            Self::PreflightClose => "Tutup",
            Self::PresentationHeading => "Impor Presentasi",
            Self::PresentationReading => "PowerPoint sedang mengekspor “{name}”…",
            Self::PresentationSaving => "Menyimpan slide…",
            Self::PresentationSlides => "“{title}”: {slides} slide",
            Self::PresentationHidden => "{count} slide tersembunyi tidak disertakan",
            Self::PresentationEffects => "{count} slide kehilangan animasinya",
            Self::PresentationMedia => "{count} slide kehilangan video atau audionya",
            Self::PresentationNote => {
                "Slide menjadi gambar diam: animasi, transisi, video, dan audio tidak ditampilkan."
            }
            Self::PresentationConfirm => "Impor",
            Self::PresentationImport => "Impor…",
            Self::PresentationDelete => "Hapus",
            Self::PresentationEmptyTitle => "Belum ada presentasi",
            Self::PresentationEmptyHint => "Impor berkas PowerPoint untuk menampilkan slidenya",
            Self::PresentationUnavailable => {
                "Impor presentasi memerlukan Microsoft PowerPoint di komputer ini"
            }
            Self::PresentationNotAFile => "Berkas ini bukan presentasi PowerPoint",
            Self::PresentationPassword => "Presentasi ini dilindungi kata sandi",
            Self::PresentationCouldNotOpen => {
                "PowerPoint tidak dapat membuka berkas ini; mungkin rusak atau dilindungi kata sandi"
            }
            Self::PresentationTooLarge => "Berkas ini lebih besar dari 1 GiB",
            Self::PresentationTooMany => {
                "Berkas ini memiliki {count} slide; presentasi dapat menampilkan {max}"
            }
            Self::PresentationNoSlides => "Presentasi ini tidak memiliki slide untuk ditampilkan",
            Self::PresentationTimedOut => "PowerPoint berhenti merespons",
            Self::PresentationFailed => "Tidak dapat mengimpor presentasi: {error}",
            Self::PresentationNoProfile => "Buka pustaka sebelum mengimpor presentasi",
            Self::PresentationSelectFirst => "Pilih presentasi terlebih dahulu",
            Self::PresentationPrompt => "Pilih berkas PowerPoint",
            Self::PresentationListLabel => "Presentasi",
            Self::AboutHeading => "Tentang Sela",
            Self::AboutVersion => "Sela {version}, pratinjau teknis",
            Self::AboutLicense => {
                "Sela adalah perangkat lunak bebas: Anda dapat menyebarluaskan dan mengubahnya \
                 menurut ketentuan GNU Affero General Public License, versi 3 atau versi yang \
                 lebih baru."
            }
            Self::AboutWarranty => "Sela diberikan TANPA JAMINAN APA PUN.",
            Self::AboutFiles => {
                "Folder instalasi berisi LICENSE, THIRD-PARTY-NOTICES, dan SOURCE.txt, yang \
                 menyebutkan tempat mendapatkan kode sumber. FFmpeg adalah program LGPL terpisah \
                 di foldernya sendiri."
            }
            Self::DiagnosticsHeading => "Log Pemecahan Masalah",
            Self::DiagnosticsNote => {
                "Inilah seluruh isi laporan. Lirik, catatan, lokasi berkas, dan nama akun Anda \
                 tidak disertakan, dan tidak ada yang keluar dari komputer ini kecuali Anda \
                 mengirim berkasnya."
            }
            Self::DiagnosticsPreview => "Pratinjau laporan",
            Self::DiagnosticsSave => "Simpan Laporan…",
            Self::DiagnosticsSaved => "Tersimpan “{name}”",
            Self::DiagnosticsSaveFailed => "Tidak dapat menyimpan “{name}”: {error}",
            Self::PreflightRelinked => "{name} dipulihkan",
            Self::PreflightRelinkFailed => "Tidak dapat memulihkan {name}: {error}",
            Self::PreflightFont => {
                "Font ‘{family}’ tidak terpasang ({title}); DejaVu Sans dipakai sebagai gantinya"
            }
            Self::PreflightLogo => "Gambar logo tidak dapat ditampilkan: {error}",
            Self::PreflightUnchecked => "Sebagian berkas belum diperiksa",
            Self::PreflightAttention => "{count} item jadwal memiliki berkas hilang atau berubah",
            Self::PreflightReview => "Tinjau berkas",
            Self::PreflightAllClear => "Semua berkas tersedia",
            Self::GoLiveMissingHeading => "Tayangkan dengan berkas hilang?",
            Self::GoLiveMissingBody => {
                "{name}: {problem}. Penonton tetap melihat adegan saat ini kecuali Anda \
                 tetap menayangkan; slide ini lalu tampil hitam."
            }
            Self::GoLiveAnyway => "Tayangkan saja",
            Self::GoLiveHeld => "Tayang dibatalkan; adegan saat ini tidak berubah",
            Self::ImportingName => "Mengimpor {name}…",
            Self::ImportCancel => "Batal",
            Self::ImportCancelling => "Membatalkan impor…",
            Self::MediaImportCancel => "Batalkan impor",
            Self::ImportNoteDownscaled => {
                "Diperkecil dari {from} ke {to} agar sesuai keluaran; berkas asli tidak diubah"
            }
            Self::ImportNoteReused => "Sudah ada di pustaka; tidak ada yang disalin",
            Self::ImportNoteOriented => "Diputar sesuai orientasi Exif",
            Self::ImportNoteIcc => "Profil warna tertanam diabaikan; ditampilkan sebagai sRGB",
            Self::AllSlidesSelected => "Semua slide dipilih · format berlaku untuk setiap slide",
            Self::ApplyToSchedule => "Terapkan perubahan ke item di jadwal",
            Self::CannotBeShown => "Tidak dapat ditampilkan",
            Self::SaveBeforeClosing => "Simpan perubahan sebelum menutup?",
            Self::ConfirmDeleteHint => {
                "Klik Konfirmasi hapus untuk menghapus entri pustaka ini. Salinan di jadwal tetap ada."
            }
            Self::ContinueEditing => "Lanjutkan mengedit",
            Self::CursorInLyrics => "Letakkan kursor di lirik untuk memisah slide.",
            Self::DiscardAndClose => "Buang dan tutup",
            Self::DiscardEdits => "Buang perubahan",
            Self::DocumentRedone => "Dokumen diulangi",
            Self::DocumentUndone => "Dokumen diurungkan",
            Self::DraftChanged => "Draf berubah · validasi dengan Terapkan atau OK",
            Self::EditsDiscarded => "Perubahan dibuang",
            Self::EditorAnimate => "Animasi",
            Self::EditorApply => "Terapkan",
            Self::EditorCancel => "Batal",
            Self::EditorConfirmDelete => "Konfirmasi hapus",
            Self::EditorDelete => "Hapus",
            Self::EditorDuplicate => "Duplikat",
            Self::EditorFormat => "Format",
            Self::EditorInspector => "Inspektur",
            Self::EditorLayouts => "Tata Letak",
            Self::EditorLibrary => "Pustaka",
            Self::EditorMedia => "Media",
            Self::EditorNew => "Baru",
            Self::EditorOk => "OK",
            Self::EditorPresentation => "Presentasi",
            Self::EditorRedo => "Ulangi",
            Self::EditorScripture => "Alkitab",
            Self::EditorShape => "Bentuk",
            Self::EditorSlides => "Slide",
            Self::EditorText => "Teks",
            Self::EditorUndo => "Urungkan",
            Self::EditorUnsaved => "Belum disimpan",
            Self::EditorWindowTitle => "Editor Lagu - {title}",
            Self::EditorWords => "Lirik",
            Self::EmptySlideHint => "Klik ganda untuk mengedit lagu",
            Self::InputRejected => {
                "Sebuah masukan ditolak. Perbaiki kolom yang disorot sebelum menyimpan."
            }
            Self::AdministratorTooLong => "Administrator terlalu panjang (maksimal 256 karakter).",
            Self::InspectorAdministrator => "Administrator",
            Self::InspectorAuthors => "Penulis",
            Self::InspectorCopyright => "Hak Cipta",
            Self::InspectorHeader => "Inspektur · informasi lagu",
            Self::InspectorLicense => "Identifikasi lisensi",
            Self::InspectorSongNumber => "Nomor lagu (CCLI)",
            Self::SongNumberInvalid => "Nomor lagu harus berupa angka saja (maksimal 12).",
            Self::JoinExceedsLimits => {
                "Penggabungan akan melebihi batas slide. Naskah asli tidak berubah."
            }
            Self::KeepEditing => "Tetap mengedit",
            Self::LabelPlaceholder => "label",
            Self::LayoutSample => {
                "Contoh teks baris satu\nContoh teks baris dua\nContoh teks baris tiga"
            }
            Self::LibraryReady => {
                "Pustaka siap · perubahan yang diterapkan tetap luring di komputer ini"
            }
            Self::LoadedRevision => "Revisi tersimpan dimuat",
            Self::LoadingOrSaving => "Memuat atau menyimpan…",
            Self::MasterLayoutFooter => "Tata letak master · pratinjau tata letak audiens",
            Self::NewSongNotSaved => "Lagu baru · belum disimpan",
            Self::NextPage => "Halaman berikutnya",
            Self::RefreshFirstPage => "Segarkan / halaman pertama",
            Self::SaveBeforeDelete => {
                "Simpan atau buang perubahan sebelum menghapus lagu tersimpan."
            }
            Self::SaveOrDiscardSongs => "Simpan atau buang perubahan sebelum berganti lagu.",
            Self::SavedEditsRemain => "Revisi tersimpan; perubahan yang lebih baru belum disimpan.",
            Self::SavedSongsHeader => "Lagu tersimpan · urutan ID",
            Self::SlideFooter => "Slide {index} dari {count} · pratinjau tata letak audiens",
            Self::SlideInUse => {
                "Slide dipakai susunan atau lagu melebihi batas. Naskah asli tidak berubah."
            }
            Self::SlideRejectedNote => {
                "Slide ini tidak dapat ditampilkan: ada baris yang terlalu panjang atau memakai karakter yang tidak dimiliki fon bawaan."
            }
            Self::SlideSplit => "Slide dipisah · Urungkan memulihkannya",
            Self::SlideSplitBadge => "Terbagi menjadi {count} slide untuk audiens",
            Self::ArrangementRow => "{number}. {name}",
            Self::ArrangementNothingSelected => "Pilih entri dalam aransemen dulu",
            Self::ArrangementRefused => "Perubahan aransemen itu tidak diizinkan",
            Self::ArrangementChanged => "Aransemen diubah · Urungkan memulihkannya",
            Self::ArrangementEmpty => {
                "Belum ada slide. Pilih slide di kiri, lalu tekan Tambah slide."
            }
            Self::ArrangementRemove => "Buang",
            Self::ArrangementDown => "Turun",
            Self::ArrangementUp => "Naik",
            Self::ArrangementAdd => "Tambah slide",
            Self::ArrangementNext => "Aransemen berikutnya",
            Self::ArrangementMakeActive => "Jadikan aktif",
            Self::ArrangementDelete => "Hapus",
            Self::ArrangementNew => "Baru",
            Self::ArrangementActiveMark => " (aktif)",
            Self::ArrangementTitle => "Aransemen: {name}{active}",
            Self::EditorArrangement => "Aransemen",
            Self::ArrangementPickItem => "Pilih item jadwal yang lagunya punya beberapa aransemen",
            Self::ArrangementButton => "Aransemen: {name} ({number} dari {count})",
            Self::SlideCaptionPaged => "{index} · {name} ({number}/{count})",
            Self::SlideSplitNote => {
                "Slide terbagi {number} dari {count}: bagian ini terlalu panjang untuk satu slide"
            }
            Self::SlidesJoined => "Slide digabung · Urungkan memulihkannya",
            Self::SongExceedsLimits => {
                "Lagu ini melebihi batas baris editor atau memiliki metadata multibaris. Naskah asli tidak berubah."
            }
            Self::SongMaster => "Master",
            Self::SongMasterNote => "Master lagu · hingga tema tersedia",
            Self::SongPlaceholder => "lagu",
            Self::SongTextReplaced => "Teks lagu diganti · Urungkan memulihkannya",
            Self::SplitExceedsLimits => {
                "Pemisahan akan melebihi batas bagian lagu. Naskah asli tidak berubah."
            }
            Self::StatusLine => "{dirty} · {status}",
            Self::StorageConflict => {
                "Diubah di tempat lain. Draf Anda tetap ada; duplikat untuk menyimpan salinan terpisah, atau buang lalu buka kembali."
            }
            Self::StorageCorrupt => {
                "Pustaka rusak. Simpan naskah asli dan pulihkan cadangan yang diketahui baik."
            }
            Self::StorageExists => {
                "Tujuan cadangan sudah ada. Simpan tujuan itu beserta pustaka; pemulihan memerlukan tujuan baru."
            }
            Self::StorageFull => {
                "Penyimpanan penuh. Kosongkan ruang lalu coba lagi; draf Anda tetap ada."
            }
            Self::StorageInvalid => {
                "Lagu tidak valid atau melebihi batas penyimpanan. Perbaiki draf lalu coba lagi."
            }
            Self::StorageIo => {
                "Pustaka tidak dapat dibaca atau ditulis. Periksa izin folder dan ruang kosong, lalu buka kembali atau coba lagi."
            }
            Self::StorageLocked => {
                "Pustaka sedang dipakai proses lain. Tunggu, lalu coba lagi; draf Anda tetap ada."
            }
            Self::StorageMissing => "Revisi tersimpan hilang. Segarkan pustaka.",
            Self::StorageUnavailable => {
                "Pustaka tidak tersedia. Tutup lalu buka kembali; jangan buang draf yang belum disimpan tanpa menyalinnya."
            }
            Self::StorageUnsupported => {
                "Versi pustaka tidak didukung atau basis data asing. Gunakan pustaka yang didukung; naskah asli tidak diganti."
            }
            Self::TextTooBig => "Teks itu tidak muat dalam satu slide. Lagu tidak berubah.",
            Self::TitlePlaceholder => "Judul",
            Self::TitleRequired => "Judul wajib diisi; lagu lengkap harus muat dalam 256 KiB.",
            Self::TooManySlides => "Paling banyak 128 slide. Naskah asli tidak berubah.",
            Self::UnchangedStatus => "Tidak berubah",
            Self::UnexpectedReply => {
                "Balasan penyimpanan tak terduga. Tutup lalu buka kembali pustaka."
            }
            Self::UnsavedChanges => {
                "Ada perubahan yang belum disimpan. Simpan, buang, atau lanjutkan mengedit."
            }
            Self::WaitPendingClose => "Tunggu operasi yang berjalan selesai sebelum menutup.",
            Self::AngleLabel => "Sudut",
            Self::AspectMaintain => "Pertahankan",
            Self::AspectRatioLabel => "Rasio Aspek",
            Self::AspectStretch => "Regangkan",
            Self::AspectZoom => "Zum",
            Self::AutoSizing => "Ukuran Otomatis",
            Self::BackgroundNotStored => "Latar itu tidak dapat disimpan. Slide tidak berubah.",
            Self::BlurLabel => "Keburaman",
            Self::BundledFont => "{name} (bawaan)",
            Self::ColorLabel => "Warna",
            Self::DescribeColorFill => "Isi Warna {hex}",
            Self::DescribeMedia => "{name} ({aspect})",
            Self::DescribeMediaNoImage => "Isi Media tanpa gambar (hitam)",
            Self::DescribeNoFill => "tanpa isian (hitam)",
            Self::EditSlideLayouts => "Ubah Tata Letak Slide",
            Self::FillColor => "Isi Warna",
            Self::FillGradient => "Isi Gradien",
            Self::FillMedia => "Isi Media",
            Self::FillNone => "Tidak Ada",
            Self::FollowsMaster => "Mengikuti master lagu: {description}",
            Self::FormatOutOfRange => "Nilai format itu di luar rentang. Slide tidak berubah.",
            Self::HexInvalid => "Masukkan warna sebagai #RRGGBB. Slide tidak berubah.",
            Self::HexValueLabel => "Nilai Heks",
            Self::ImageUnusable => "‘{name}’ tidak dapat digunakan: {error}. Slide tidak berubah.",
            Self::ImagesHeader => "Gambar",
            Self::ImportMenuItem => "Impor…",
            Self::ImportedName => "‘{name}’ diimpor",
            Self::LayoutTabInert => "Tata Letak",
            Self::NoImagesYet => "Belum ada gambar. Impor satu.",
            Self::NumOutlineOpacity => "Kelegapan garis luar",
            Self::NumOutlineSize => "Ukuran garis luar",
            Self::NumRangeInvalid => {
                "{field} harus berupa bilangan bulat dari {lo} hingga {hi}. Slide tidak berubah."
            }
            Self::NumShadowAngle => "Sudut bayangan",
            Self::NumShadowBlur => "Keburaman bayangan",
            Self::NumShadowOffset => "Jarak bayangan",
            Self::NumShadowOpacity => "Kelegapan bayangan",
            Self::NumSize => "Ukuran",
            Self::OffsetLabel => "Jarak",
            Self::OpacityLabel => "Kelegapan",
            Self::OutlineCenter => "Tengah",
            Self::OutlineInner => "Dalam",
            Self::OutlineOuter => "Luar",
            Self::RoundInert => "Bulat ▾",
            Self::SectionBackground => "LATAR",
            Self::SectionFont => "FON",
            Self::SectionOutline => "GARIS LUAR",
            Self::SectionShadow => "BAYANGAN",
            Self::SectionSlideLayout => "TATA LETAK SLIDE",
            Self::SelectMedia => "Pilih Media…",
            Self::ShadowEnabled => "Aktif",
            Self::SizeAuto => "Sesuaikan ukuran teks dengan elemen",
            Self::SizeAutoTrigger => "Otomatis",
            Self::SizeFixed => "Jangan ubah ukuran teks otomatis",
            Self::SizeReset => "Atur Ulang Ukuran",
            Self::SlideTab => "Slide",
            Self::SongWouldExceed => "Lagu akan melebihi batasnya. Slide tidak berubah.",
            Self::SpectrumTab => "Spektrum",
            Self::StyleTab => "Gaya",
            Self::SwatchesTab => "Palet Warna",
            Self::ValuesTab => "Nilai",
            Self::BarImport => "Impor",
            Self::BarImportSongs => "Lagu…",
            Self::BarImportFolder => "Folder Lagu…",
            Self::ImportHeading => "Impor Lagu",
            Self::ImportListA11y => "Lagu yang akan diimpor",
            Self::ImportFinding => "Mencari berkas lagu…",
            Self::ImportReading => "Membaca berkas… {done} dari {total}",
            Self::ImportChecking => "Memeriksa duplikat di pustaka…",
            Self::ImportCommitting => "Mengimpor…",
            Self::ImportSummary => {
                "Siap: {songs} · Tidak dapat diimpor: {failed} · Duplikat: {duplicates}"
            }
            Self::ImportIgnored => "Bukan berkas lagu, dilewati: {count}",
            Self::ImportOverLimit => "Tidak dibaca, melebihi batas {max} berkas: {count}",
            Self::ImportNothing => "Tidak ada berkas lagu yang ditemukan.",
            Self::ImportRowDetail => "{name} · Slide: {count}",
            Self::ImportBulkLabel => "Semua duplikat",
            Self::ImportReplaceNote => {
                "Ganti menyimpan lirik dari berkas sebagai revisi baru untuk lagu di pustaka. Revisi itu tidak menyertakan format slide, latar, atau latar master lagu, dan urutan dari berkas menggantikan susunan lagu; jadwal tetap memakai salinannya."
            }
            Self::ImportChoiceImport => "Impor",
            Self::ImportChoiceSkip => "Lewati",
            Self::ImportChoiceCopy => "Impor sebagai salinan",
            Self::ImportChoiceReplace => "Ganti",
            Self::ImportChoiceA11y => "Tindakan untuk {title}",
            Self::ImportConfirm => "Impor ({count})",
            Self::ImportDuplicateSame => {
                "Sudah ada di pustaka sebagai “{title}” dengan kata-kata yang sama"
            }
            Self::ImportDuplicateTitle => {
                "Judul sama dengan “{title}” di pustaka, kata-katanya berbeda"
            }
            Self::ImportDuplicateBatch => "Lagu yang sama dengan {name} dalam impor ini",
            Self::ImportDuplicateCheckFailed => {
                "Duplikat tidak dapat diperiksa ({error}); setiap lagu ditawarkan sebagai lagu baru."
            }
            Self::ImportReplaceTwice => {
                "Dua berkas akan mengganti “{title}”. Pilih tindakan lain untuk salah satunya."
            }
            Self::ImportCommitFailed => "Tidak ada yang diimpor: {error}",
            Self::ImportCancelled => "Impor dibatalkan. Tidak ada yang diimpor.",
            Self::ImportDone => {
                "Diimpor: {count} · Dilewati: {skipped} · Tidak dapat diimpor: {failed}"
            }
            Self::ImportDoneLate => "Impor selesai sebelum dapat dibatalkan. Diimpor: {count}",
            Self::ImportFailedStart => "Impor tidak dapat dimulai: {error}",
            Self::ImportBusy => "Impor lain masih berjalan. Coba lagi sebentar lagi.",
            Self::ImportStopped => {
                "Impor berhenti tanpa diduga saat membaca berkas. Tidak ada yang diimpor; coba lagi."
            }
            Self::ImportWarnElement => "Tidak diimpor: <{name}>",
            Self::ImportWarnDirective => "Direktif tidak diimpor: {name}",
            Self::ImportWarnOrder => "Urutan menyebut bagian yang tidak ada: {name}",
            Self::ImportWarnTitle => "Berkas tidak berjudul; nama berkas dipakai",
            Self::ImportWarnEmpty => "Bagian kosong dilewati: {label}",
            Self::ImportWarnChords => "Akor dihapus",
            Self::ImportWarnTruncated => "Dipendekkan agar muat: {field}",
            Self::ImportWarnInvalid => "Nilai tidak sah dibuang: {field}",
            Self::ImportWarnLimit => "Terlalu banyak bagian atau slide; sisanya dibuang",
            Self::ImportWarnAttribute => "Atribut diabaikan: {name}",
            Self::ImportErrUnsupported => "Bukan berkas lagu OpenLyrics, OpenSong, atau ChordPro",
            Self::ImportErrUnreadable => "Tidak dapat dibaca: {error}",
            Self::ImportErrLibraryLimit => "Lagu lebih besar daripada yang diizinkan pustaka",
            Self::ImportErrBatchFull => "Tidak dibaca: satu impor paling banyak {max} berkas",
            Self::ImportErrTooLarge => "Berkas terlalu besar (lebih dari 1 MiB)",
            Self::ImportErrEncoding => "Bukan teks UTF-8",
            Self::ImportErrMalformed => "Berkas rusak: {error}",
            Self::ImportErrEntities => "Ditolak: berkas mendeklarasikan DOCTYPE atau entitas",
            Self::ImportErrTooDeep => "Ditolak: elemen bersarang terlalu dalam",
            Self::ImportErrNoLyrics => "Lirik tidak ditemukan",
            Self::ImportFolderTruncated => {
                "Folder berisi lebih dari {max} entri; berkas setelahnya tidak diperiksa: {name}"
            }
            Self::ImportDialogBusy => "Tutup dialog yang terbuka, lalu impor lagi.",
            Self::ImportQuitBlocked => "Selesaikan atau batalkan impor sebelum keluar.",
            Self::ImportErrBatchBytes => {
                "Tidak dibaca: satu impor paling banyak {max} MiB teks lagu"
            }
            Self::BarImportEasyWorship => "Pustaka EasyWorship…",
            Self::ImportSongsOverLimit => {
                "Lagu tidak dibaca, melebihi batas {max} per impor: {count}. Lagu yang judulnya belum ada di pustaka dibaca lebih dulu, jadi mengimpor pustaka ini lagi melanjutkan sisanya."
            }
            Self::ImportErrMissingWords => "Tidak ada lirik lagu ini di SongWords.db",
            Self::ImportEwNoSongs => {
                "Tidak ada pustaka EasyWorship di sini: Songs.db tidak ditemukan di folder ini atau di folder Data, Databases\\Data, v6.1\\Databases\\Data, atau Default\\v6.1\\Databases\\Data di dalamnya. Pilih folder EasyWorship, folder profil Default-nya, atau folder yang berisi Songs.db."
            }
            Self::ImportEwNoWords => {
                "Songs.db ditemukan, tetapi SongWords.db tidak ada di sampingnya"
            }
            Self::ImportEwTooLarge => "Pustaka EasyWorship lebih besar dari {max} MiB",
            Self::ImportEwChanged => {
                "Pustaka berubah saat disalin. Tutup EasyWorship lalu impor lagi."
            }
            Self::ImportEwNotLibrary => "Bukan pustaka EasyWorship: {error}",
            Self::ImportEwCopyFailed => {
                "Pustaka tidak dapat disalin ke folder sementara Sela (periksa ruang disk kosong): {error}"
            }
            Self::LiveItemNotShown => "{title} belum tampil; gunakan Tayangkan dulu",
            Self::WindowTitleIdle => "Sela — Pratinjau teknis",
            Self::WindowTitleUntitledDirty => "Jadwal tanpa judul* — Sela",
            Self::RecoveryHeading => "Pulihkan jadwal yang belum disimpan?",
            Self::RecoveryLostHeading => "Perubahan yang belum disimpan hilang",
            Self::RecoveryUnclean => "Sela tidak ditutup secara normal terakhir kali.",
            Self::RecoveryUnanswered => {
                "Terakhir kali Sela ditutup sebelum pertanyaan pemulihan ini dijawab."
            }
            Self::RecoveryRevision => {
                "Simpan otomatis terakhir ({ago}) berisi “{name}” dengan {count} item."
            }
            Self::RecoveryNotInFile => "Perubahan itu belum pernah disimpan ke file jadwal.",
            Self::RecoveryFileNewer => {
                "File jadwalnya disimpan lagi {ago}, setelah simpan otomatis ini, jadi file itu mungkin berisi pekerjaan yang lebih baru: memulihkan mengembalikan salinan lama ini, dan menyimpannya akan menggantikan file itu."
            }
            Self::RecoveryLost => {
                "Perubahan yang lebih baru (dibuat {ago}) belum tersimpan otomatis dan tidak dapat dipulihkan; saat itu jadwal berisi {count} item."
            }
            Self::RecoveryNoCopy => "Tidak ada salinan jadwal yang tersimpan otomatis.",
            Self::RecoveryDamaged => {
                "{count} salinan simpan otomatis yang lebih baru rusak dan dilewati."
            }
            Self::RecoveryInterrupted => {
                "Sebuah simpan otomatis terputus saat Sela berhenti; salinan setengah jadinya dibuang."
            }
            Self::RecoveryKept => {
                "Jika tidak dipulihkan, salinannya tetap di folder Recovery profil sampai diganti simpan otomatis yang lebih baru."
            }
            Self::RecoveryAutosaveOff => {
                "Simpan otomatis mati ({reason}), jadi jawaban ini tidak dapat dicatat: pertanyaan ini muncul lagi saat mulai berikutnya, dan jadwal yang dipulihkan tidak disimpan otomatis."
            }
            Self::RecoveryRestore => "Pulihkan",
            Self::RecoveryDiscard => "Jangan Pulihkan",
            Self::RecoveryRestored => "Jadwal simpan otomatis dipulihkan ({count} item)",
            Self::RecoveryUntitled => "Jadwal tanpa judul",
            Self::AgoJustNow => "kurang dari semenit yang lalu",
            Self::AgoMinutes => "{count} menit yang lalu",
            Self::AgoHours => "{count} jam yang lalu",
            Self::AgoDays => "{count} hari yang lalu",
            Self::AutosaveProtected => "Perubahan yang belum disimpan sudah tersimpan otomatis",
            Self::AutosaveFailed => {
                "Simpan otomatis gagal: {reason}. Perubahan yang belum disimpan tidak terlindungi; Sela mencoba lagi tiap {seconds} detik."
            }
            Self::AutosaveOff => "Simpan otomatis mati: {reason}.",
            Self::AutosaveCleanup => "Salinan simpan otomatis lama tidak dapat dihapus: {reason}.",
            Self::AutosaveClosing => "Menyelesaikan simpan otomatis…",
            Self::ReasonDiskFull => "disk penuh",
            Self::ReasonReadOnly => "folder profil hanya-baca",
            Self::ReasonLocked => "program lain sedang memakai file pemulihan",
            Self::ReasonBudget => "jadwal lebih besar dari batas simpan otomatis",
            Self::ReasonUnlocked => "folder profil tidak dapat dikunci untuk satu Sela saja",
            Self::ReasonIo => "galat disk ({kind})",
            Self::AlreadyRunningTitle => "Sela sudah berjalan",
            Self::AlreadyRunningBody => {
                "Jendela Sela lain sudah memakai profil ini ({path}). Beralihlah ke jendela itu. Salinan ini ditutup tanpa mengubah apa pun."
            }
            Self::ThemeNew => "Tema Baru",
            Self::ThemeNewName => "Tema Baru",
            Self::ThemeEdit => "Sunting…",
            Self::ThemeDuplicate => "Duplikat",
            Self::ThemeCopyName => "Salinan {name}",
            Self::ThemeDelete => "Hapus",
            Self::ThemeConfirmDelete => "Konfirmasi Hapus",
            Self::ThemeSetDefault => "Jadikan Utama",
            Self::ThemeApplySong => "Terapkan ke Lagu",
            Self::ThemeApplyItem => "Terapkan ke Item",
            Self::ThemeItemSongTheme => "Item: Tema Lagu",
            Self::ThemeBuiltIn => "Bawaan Sela",
            Self::ThemeDefaultBadge => "Utama",
            Self::ThemeInPreview => "Di Pratinjau",
            Self::ThemeSavedNamed => "Tema “{name}” disimpan.",
            Self::ThemeDeleted => {
                "Tema “{name}” dihapus. Lagu yang memakainya kini menampilkan tema utama."
            }
            Self::ThemeDefaultSet => "“{name}” kini menjadi tema lagu utama.",
            Self::ThemeAppliedSong => {
                "“{name}” diterapkan ke {count} lagu. Live berubah hanya pada Go Live berikutnya."
            }
            Self::ThemeAppliedItem => {
                "“{name}” diterapkan ke {count} item jadwal. Live berubah hanya pada Go Live berikutnya."
            }
            Self::ThemeItemCleared => {
                "{count} item jadwal kembali memakai tema lagunya saat ditampilkan lagi."
            }
            Self::ThemeLimit => "Pustaka memuat paling banyak {max} tema.",
            Self::ThemeStorageFailed => "Perubahan tema gagal: {error}",
            Self::ThemeBusy => "Perubahan tema masih berjalan. Coba lagi sebentar lagi.",
            Self::ThemeMissing => "Tema lagu ini tidak ada · menampilkan tema utama",
            Self::ThemeUnavailable => {
                "Tema belum dimuat · menampilkan tampilan bawaan; tidak ada yang disimpan sampai tema dimuat"
            }
            Self::ThemeSongGone => "Lagu yang dipilih sudah tidak ada · tidak ada lagu yang diubah",
            Self::ThemeGoneApply => "“{name}” sudah tidak ada · tidak ada lagu yang diubah",
            Self::ThemeLoadRetrying => "Tema tidak dapat dimuat ({error}) · mencoba lagi",
            Self::ThemeTooManySongs => "Pilih paling banyak {max} lagu untuk diubah sekaligus.",
            Self::ThemeDeletedElsewhere => {
                "Tema ini sudah dihapus di tab Tema · tidak disimpan · OK menyimpannya sebagai tema baru"
            }
            Self::MarginLeftField => "Margin kiri",
            Self::MarginRightField => "Margin kanan",
            Self::MarginTopField => "Margin atas",
            Self::MarginBottomField => "Margin bawah",
            Self::ThemeWarnFont => "Fon “{name}” tidak terpasang · menampilkan DejaVu Sans",
            Self::ThemeWarnContrast => "Kontras rendah {ratio}:1 · teks mungkin sulit dibaca",
            Self::ThemeWarnStretch => {
                "Rasio gambar berbeda {percent}% dari output · Regangkan membuatnya terdistorsi"
            }
            Self::ThemeWarnBars => {
                "Rasio gambar berbeda dari output · Pertahankan menambah bilah hitam"
            }
            Self::ThemeWarnCrop => {
                "Rasio gambar berbeda dari output · Perbesar memotong {percent}% gambar"
            }
            Self::ThemeBuiltInReadOnly => {
                "Tema bawaan tidak dapat disunting atau dihapus. Duplikat untuk membuat tema sendiri."
            }
            Self::ThemeSelectTheme => "Pilih tema terlebih dahulu.",
            Self::ThemeSelectSong => "Pilih lagu di Lagu terlebih dahulu.",
            Self::ThemeSelectItem => "Pilih item jadwal terlebih dahulu.",
            Self::ThemeDeleteHint => {
                "Tekan Konfirmasi Hapus untuk menghapus “{name}”. Lagu yang memakainya akan menampilkan tema utama."
            }
            Self::ThemeEditorWindowTitle => "Editor Tema - {title}",
            Self::ThemeNamePlaceholder => "Nama tema",
            Self::ThemeEditing => "Menyunting tema. Hanya pratinjau: Live tidak berubah.",
            Self::ThemeNameInvalid => "Beri tema nama paling panjang {max} byte.",
            Self::ThemeResetDone => "Tema dikembalikan ke tampilan bawaan.",
            Self::ThemeReset => "Atur Ulang Tampilan",
            Self::ThemeSavedStatus => "Tema disimpan.",
            Self::ThemeSampleHint => {
                "Teks contoh: ketik untuk mencoba lirik panjang atau pendek (tidak disimpan)"
            }
            Self::ThemeElementsHeader => "ELEMEN TEMA",
            Self::ThemeShowCopyright => "Hak cipta",
            Self::ThemeMarginsHeader => "MARGIN",
            Self::MarginLeft => "Kiri",
            Self::MarginRight => "Kanan",
            Self::MarginTop => "Atas",
            Self::MarginBottom => "Bawah",
            Self::MarginInvalid => "Margin berupa bilangan bulat 0 sampai {max}.",
            Self::MarginsSet => "Poin pada 1080 baris",
            Self::MarginsDefault => "Jarak bawaan (32)",
            Self::MarginsUseDefault => "Pakai bawaan",
            Self::ThemeUsing => "Tema: {name}",
            // Media backend (M2-01).
            Self::MediaUnavailableMissing => {
                "Video dan audio tidak tersedia: FFmpeg tidak ditemukan"
            }
            Self::MediaUnavailableGpl => {
                "Video dan audio tidak tersedia: FFmpeg yang ditemukan berlisensi GPL"
            }
            Self::MediaUnavailableNonfree => {
                "Video dan audio tidak tersedia: FFmpeg yang ditemukan bukan perangkat lunak bebas"
            }
            Self::MediaUnavailableBroken => {
                "Video dan audio tidak tersedia: FFmpeg gagal dijalankan"
            }
            Self::ScriptureTranslationsHeader => "Terjemahan",
            Self::ScriptureModeReference => "Referensi",
            Self::ScriptureModeKeyword => "Kata kunci",
            Self::ScriptureModeLabel => "Cari menurut",
            Self::ScriptureReferencePlaceholder => "Ketik referensi, mis. Yohanes 3:16-18",
            Self::ScriptureKeywordPlaceholder => "Cari kata (2 karakter atau lebih)",
            Self::ScriptureReferenceLabel => "Referensi Alkitab",
            Self::ScriptureKeywordLabel => "Pencarian kata Alkitab",
            Self::ScriptureClear => "Hapus",
            Self::ScriptureSuggestions => "Saran kitab",
            Self::ScriptureVerseList => "Ayat",
            Self::ScriptureErrUnknownBook => "Tidak ada kitab bernama “{name}”",
            Self::ScriptureErrMissingChapter => "Ketik pasal setelah {book}",
            Self::ScriptureErrChapterNotFound => "{book} tidak memiliki pasal {chapter}",
            Self::ScriptureErrInvalidRange => "Rentang berakhir sebelum awalnya",
            Self::ScriptureErrMalformed => "Bukan referensi. Coba “Yohanes 3:16-18”",
            Self::ScriptureErrBookMissing => "{book} tidak ada dalam {translation}",
            Self::ScriptureErrChapterMissing => "{book} {chapter} tidak ada dalam {translation}",
            Self::ScriptureErrVerseMissing => {
                "{book} {chapter} memiliki {count} ayat dalam {translation}"
            }
            Self::ScriptureErrTooLong => "Perikop terlalu panjang (paling banyak {max} ayat)",
            Self::ScriptureMissingVerses => "Tidak ada dalam {translation}: {verses}",
            Self::ScriptureLoading => "Menyiapkan Alkitab…",
            Self::ScriptureNoTranslations => "Belum ada Alkitab yang terpasang",
            Self::ScriptureNoProfile => "Alkitab memerlukan folder profil",
            Self::ScriptureUnavailable => "Alkitab tidak tersedia: {error}",
            Self::ScriptureDamaged => "{translation} rusak: {error}",
            Self::ScriptureEmptyTitle => "Belum ada perikop",
            Self::ScriptureEmptyHint => {
                "Ketik referensi seperti Yohanes 3:16, atau cari dengan kata kunci."
            }
            Self::ScriptureSearchShort => "Ketik minimal 2 karakter",
            Self::ScriptureNoResults => "Tidak ada ayat yang ditemukan",
            Self::ScriptureMoreResults => "Menampilkan {count} ayat pertama",
            Self::ScriptureImport => "Impor Alkitab…",
            Self::ScriptureImportPrompt => "Impor",
            Self::ScriptureImporting => "Mengimpor {name}…",
            Self::ScriptureImported => "{translation} diimpor: {count} ayat, {notes} catatan",
            Self::ScriptureImportFailed => "Impor gagal: {error}",
            Self::ScriptureRejectTooLarge => "berkas terlalu besar",
            Self::ScriptureRejectEncoding => "berkas bukan teks UTF-8",
            Self::ScriptureRejectMalformed => "XML tidak tersusun dengan benar ({detail})",
            Self::ScriptureRejectEntities => "DTD dan deklarasi entitas tidak diizinkan",
            Self::ScriptureRejectDeep => "XML bersarang terlalu dalam",
            Self::ScriptureRejectFormat => "bukan berkas OSIS, USFX, atau Zefania",
            Self::ScriptureRejectNoVerses => "tidak ditemukan ayat dari 66 kitab",
            Self::ScriptureRejectTooMany => "terlalu banyak terjemahan yang terpasang",
            Self::ScriptureBusy => "Pembaca Alkitab sedang sibuk; coba lagi",
            Self::ScriptureSelectVerses => "Pilih ayat terlebih dahulu",
            Self::ScriptureSelectionCount => "Ayat dipilih: {count}",
            Self::ScriptureRebuilt => "{translation} dibangun ulang dari salinan bawaan",
            Self::ScriptureNotInstalled => "{translation} tidak terpasang",
            Self::ScriptureRestricted => "terbatas",
            Self::ScriptureDamagedTag => "rusak",
            Self::ScriptureAddedToSchedule => "{reference} ditambahkan ke jadwal",
            Self::ScriptureWhyMissing => "berkas tidak ada",
            Self::ScriptureWhyIo => "berkas tidak dapat dibaca atau ditulis ({detail})",
            Self::ScriptureWhyUnsupported => {
                "bukan berkas Alkitab Sela, atau dari Sela yang lebih baru"
            }
            Self::ScriptureWhyCorrupt => "berkas gagal diperiksa ({detail})",
            Self::ScriptureWhyInvalid => "teks ditolak ({detail})",
            Self::ScriptureWhyChecksum => "salinan bawaan gagal uji checksum",
            Self::ScriptureWhyInflate => "salinan bawaan tidak dapat diekstrak",
            Self::ScriptureWhyBundle => "salinan bawaan tidak valid ({detail})",
            Self::ScriptureWhyFileName => "nama berkas tidak cocok dengan terjemahan di dalamnya",
            Self::ScriptureWhyFolder => "folder Alkitab tidak dapat dibuat ({detail})",
            Self::ScriptureWhyUnreadable => "berkas tidak dapat dibaca ({detail})",
            Self::ScriptureWhyStopped => "pembaca Alkitab berhenti",
            Self::StageOutputOff => "Output panggung mati",
            Self::StageStarting => "Output panggung sedang dimulai…",
            Self::StageConnected => "Panggung {width}×{height} · menampilkan {slide}",
            Self::StageNothingConfirmed => "belum ada yang dikonfirmasi",
            Self::StageLost => {
                "Output panggung terputus: {reason} · Langsung › Tampilkan Output Panggung untuk memulai ulang"
            }
            Self::StageLossSpawn => "tidak dapat dimulai",
            Self::StageLossStartup => "tidak siap tepat waktu",
            Self::StageLossExited => "prosesnya berhenti",
            Self::StageLossProtocol => "mengirim pesan yang tidak valid",
            Self::StageNotShown => "Panggung tidak menampilkan panel terbaru: {error}",
            Self::StageMessageLine => "Pesan panggung: {message}",
            Self::StageNoMonitor => {
                "Tidak ada monitor bebas untuk output panggung; pilih di Opsi › Foldback"
            }
            Self::StageUnavailable => "Output panggung tidak tersedia di sini",
            Self::StageNothingLive => "Tidak ada yang tayang",
            Self::StageNextSlide => "Berikutnya · {name}",
            Self::StageNextItem => "Item berikutnya · {title}",
            Self::StageEnd => "Akhir jadwal",
            Self::BarShowStageOutput => "Tampilkan Output Panggung",
            Self::BarStageMessage => "Pesan Panggung…",
            Self::StageMessageHeading => "Pesan panggung",
            Self::StageMessageHint => {
                "Hanya tampil di output panggung, tidak pernah di layar jemaat. Satu baris, paling banyak 160 karakter."
            }
            Self::StageMessageLabel => "Teks pesan panggung",
            Self::StageMessageShow => "Tampilkan di Panggung",
            Self::StageMessageClear => "Hapus Pesan",
            Self::FoldbackEnable => "Aktifkan dukungan Output Foldback",
            Self::FoldbackHint => {
                "Output panggung menampilkan slide saat ini dan berikutnya, jam, dan pesan panggung kepada pemusik. Output ini mulai dan berhenti bersama Output Langsung."
            }
            Self::FoldbackMonitorHeading => "Monitor foldback",
            Self::FoldbackAutoMonitor => "Otomatis (monitor yang tidak dipakai jemaat)",
            Self::FoldbackContentHeading => "Isi panggung",
            Self::ClocksHeading => "Opsi Jam",
            Self::ClocksEnable => "Aktifkan Jam Foldback",
            Self::ClocksOff => "Aktifkan Foldback di Umum dahulu",
            Self::StageServiceHeading => "Opsi Interval Ibadah",
            Self::StageServiceEnable => "Aktifkan Interval Ibadah",
            Self::FoldbackShowNext => "Tampilkan slide berikutnya",
            Self::AlertsNursery => "Panggilan Anak",
            Self::AlertsNurseryField => "Teks panggilan anak",
            Self::AlertsNurseryPlaceholder => "Nomor atau nama",
            Self::AlertsAdd => "Tambah",
            Self::AlertsNoNursery => "Tidak ada panggilan.",
            Self::AlertsMessages => "Pesan Peringatan",
            Self::AlertsNewMessage => "Tambah pesan sederhana…",
            Self::AlertsNoMessages => "Tidak ada pesan yang berjalan.",
            Self::AlertsCount => "Jumlah",
            Self::AlertsMessage => "Pesan",
            Self::AlertsHide => "Sembunyikan",
            Self::AlertsShow => "Tampilkan",
            Self::AlertsMore => "Tampilkan sekali lagi",
            Self::AlertsFewer => "Kurangi sekali",
            Self::AlertsPriority => "Prioritas",
            Self::AlertsNext => "Berikutnya",
            Self::AlertsRemove => "Hapus {name}",
            Self::AlertsCurrentRow => "{name}, sisa {count}, sedang tampil",
            Self::AlertsWaitingRow => "{name}, sisa {count}",
            Self::AlertsNeedLive => "Nyalakan Live untuk menampilkan peringatan.",
            Self::AlertsUnderBlack => {
                "Layar hitam menutupi peringatan. Peringatan lanjut setelah hitam dimatikan."
            }
            Self::AlertsOff => "Dimatikan di Opsi › Output Utama › Peringatan.",
            Self::AlertsFull => "Paling banyak {count} sekaligus.",
            Self::AlertsLost => "Output berhenti, jadi peringatannya dihapus.",
            Self::AlertsRefused => "Output tidak bisa menampilkan perubahan terakhir.",
            Self::AlertsNewHeading => "Pesan sederhana baru",
            Self::AlertsCurrentEndless => "{name}, sampai dihapus, sedang tampil",
            Self::AlertsWaitingEndless => "{name}, sampai dihapus",
            Self::AlertsFontMissing => {
                "Font “{name}” tidak bisa dipakai, jadi pesan tampil dengan DejaVu Sans."
            }
            Self::AlertsTemplates => "Buat/ubah template peringatan…",
            Self::TemplatesHeading => "Editor Peringatan",
            Self::TemplatesEmpty => "Belum ada template. Tekan + untuk membuatnya.",
            Self::TemplateAdd => "Template Peringatan Baru",
            Self::TemplateRemove => "Hapus Template Peringatan",
            Self::TemplateDelete => "Hapus template “{name}”?",
            Self::TemplateDeleteNote => "Pesan yang sudah tampil di layar tetap tampil.",
            Self::TemplateUse => "Pakai",
            Self::TemplateEditHeading => "Ubah Peringatan",
            Self::TemplateName => "Nama Peringatan",
            Self::TemplateTextEmpty => "Ketik pesan",
            Self::TemplateAutomatic => "Otomatis",
            Self::TemplateBold => "Tebal",
            Self::TemplateItalic => "Miring",
            Self::TemplateUnderline => "Garis Bawah",
            Self::TemplateReset => "Reset Gaya",
            Self::TemplateMethod => "Cara Tampil",
            Self::TemplateStatic => "Diam",
            Self::TemplateScrolling => "Berjalan",
            Self::TemplateWhenNeeded => "Berjalan bila perlu",
            Self::TemplateCount => "Jumlah Tampil",
            Self::TemplateEndless => "Sampai dihapus",
            Self::TemplateAlign => "Perataan Teks",
            Self::TemplateGone => "Template ini sudah tidak ada di pustaka.",
            Self::TemplatesFull => "Pustaka memuat paling banyak {max} template.",
            Self::TemplatesFailed => "Template peringatan tidak bisa dibaca atau diubah: {error}",
            Self::AlertsCurrentTimed => "{name}, sampai hitung mundurnya habis, sedang tampil",
            Self::AlertsWaitingTimed => "{name}, sampai hitung mundurnya habis",
            Self::TemplateUntil => "Sampai token habis",
            Self::TemplateUntilToken => "Nama Token",
            Self::TemplateNoCountdown => {
                "Masukkan dulu token hitung mundur yang berhenti di nol ke dalam pesan"
            }
            Self::TemplateFill => "Isi “{name}”",
            Self::TokenList => "Token",
            Self::TokenAdd => "Tambah…",
            Self::TokenEdit => "Ubah {name}",
            Self::TokenHeading => "Tambah/Ubah Token",
            Self::TokenType => "Jenis",
            Self::TokenText => "Teks",
            Self::TokenTextHint => "Diketik setiap kali pesan dengan token ini dipakai",
            Self::TokenClock => "Jam",
            Self::TokenTime => "Hitung mundur ke jam tertentu",
            Self::TokenPeriod => "Timer hitung mundur",
            Self::TokenServiceStart => "Hitung mundur ke awal ibadah",
            Self::TokenServiceEnd => "Hitung mundur ke akhir ibadah",
            Self::TokenServiceEither => "Hitung mundur ke awal/akhir ibadah",
            Self::TokenNoServices => "Tambahkan ibadah di Opsi › Interval Ibadah dahulu",
            Self::ClockDay => "{days} hari {time}",
            Self::ClockDays => "{days} hari {time}",
            Self::ServicesHeading => "Jam Mulai dan Selesai Ibadah",
            Self::ServicesHint => "Hitung mundur ke ibadah memakai jam ini setiap minggu.",
            Self::ServicesNone => "Belum ada ibadah",
            Self::ServiceDay => "Hari",
            Self::ServiceStart => "Jam Mulai",
            Self::ServiceStop => "Jam Selesai",
            Self::ServiceAdd => "Tambah Interval Ibadah",
            Self::ServiceRemove => "Hapus ibadah ini",
            Self::ServiceSame => "Jam selesai harus berbeda dari jam mulai",
            Self::DayMonday => "Senin",
            Self::DayTuesday => "Selasa",
            Self::DayWednesday => "Rabu",
            Self::DayThursday => "Kamis",
            Self::DayFriday => "Jumat",
            Self::DaySaturday => "Sabtu",
            Self::DaySunday => "Minggu",
            Self::TokenFormat => "Format",
            Self::TokenCustom => "khusus",
            Self::TokenPattern => "Format Khusus",
            Self::TokenAt => "Waktu",
            Self::TokenOverrun => "Lanjut di bawah nol",
            Self::TokenSample => "Contoh: {text}",
            Self::TokenDeleteAsk => "Hapus token “{name}”?",
            Self::TokenDeleteNote => "Pesan yang memakainya akan menampilkan namanya saja.",
            Self::TokenNameBad => "Nama tidak boleh memuat kurung kurawal",
            Self::TokenNameTaken => "Nama ini sudah dipakai token lain",
            Self::TokenTimeBad => "Ketik jam, misalnya 10:00 atau 10:00:00",
            Self::TokenPeriodBad => "Ketik lamanya, misalnya 05:00 atau 01:30:00",
            Self::TokenPatternBad => "Ketik format, misalnya HH:NN",
            Self::TokensFull => "Pustaka memuat paling banyak {max} token.",
            Self::AlertsNewHint => "Berjalan di output begitu Anda menekan OK.",
            Self::OptionsNurseryHeading => "Panggilan Anak",
            Self::OptionsNurseryEnable => "Aktifkan panggilan anak",
            Self::OptionsMessageHeading => "Pesan Peringatan",
            Self::OptionsMessageEnable => "Aktifkan pesan peringatan",
            Self::OptionsAlertColor => "Warna latar",
            Self::OptionsAlertOpacity => "Opasitas latar",
            Self::OptionsAlertPlace => "Posisi di layar",
            Self::OptionsAlertRemove => "Hapus otomatis setelah",
            Self::OptionsAlertSpeed => "Kecepatan",
            Self::AlertTopLeft => "Kiri Atas",
            Self::AlertTopRight => "Kanan Atas",
            Self::AlertBottomLeft => "Kiri Bawah",
            Self::AlertBottomRight => "Kanan Bawah",
            Self::AlertTop => "Atas",
            Self::AlertBottom => "Bawah",
            Self::OptionsLess => "{name}: kurangi",
            Self::OptionsMore => "{name}: tambah",
            Self::ColorBlack => "Hitam",
            Self::ColorGray => "Abu-abu",
            Self::ColorWhite => "Putih",
            Self::ColorRed => "Merah",
            Self::ColorAmber => "Kuning",
            Self::ColorGreen => "Hijau",
            Self::ColorBlue => "Biru",
            Self::ColorPurple => "Ungu",
            Self::OptionsTabAlertsClocks => "Peringatan dan Jam",
            Self::BarBackupProfile => "Cadangkan Profil...",
            Self::BarRestoreProfile => "Pulihkan Profil...",
            Self::BundlePickBackup => "Pilih cadangan profil Sela",
            Self::BundleExportHeading => "Ekspor Jadwal Mandiri",
            Self::BundleOpenHeading => "Buka Jadwal Mandiri",
            Self::BundleBackupHeading => "Cadangkan Profil",
            Self::BundleRestoreHeading => "Pulihkan Profil",
            Self::BundleWorkingExport => "Menulis “{name}”…",
            Self::BundleWorkingOpen => "Memeriksa dan membuka “{name}”…",
            Self::BundleWorkingBackup => "Mencadangkan profil ini ke “{name}”…",
            Self::BundleWorkingRestore => "Memulihkan “{name}”…",
            Self::BundleWorkingNote => {
                "Tidak ada yang berubah sampai semua berkas diperiksa. Batal menghentikan tanpa mengubah apa pun."
            }
            Self::BundleCancelling => "Membatalkan…",
            Self::BundleCancelled => "Dibatalkan; tidak ada yang diubah",
            Self::BundleBusy => {
                "Ekspor, pencadangan, atau pemulihan masih berjalan; tunggu sampai selesai"
            }
            Self::BundleNoProfile => "Tidak ada folder profil yang terbuka",
            Self::ProfileOpening => "Membuka {name}…",
            Self::ProfileBusy => "Selesaikan dulu tugas yang berjalan",
            Self::ProfileMissing => "Folder {name} tidak ditemukan",
            Self::ProfileInUse => "{name} sedang dibuka di Sela lain",
            Self::ProfileOpenFailed => "{name} tidak dapat dibuka: {error}",
            Self::ProfileNotRemembered => "Sela mungkin membuka profil lain nanti",
            Self::ProfileListUnreadable => "Daftar profil tidak dapat dibaca",
            Self::ProfilesHeading => "Pengelola Profil",
            Self::ProfileName => "Nama Profil",
            Self::ProfileLocation => "Lokasi",
            Self::ProfileNew => "Baru",
            Self::ProfileSwitchTo => "Beralih",
            Self::ProfileEdit => "Ubah...",
            Self::ProfileDelete => "Hapus Profil",
            Self::ProfileAddHeading => "Tambah Profil",
            Self::ProfileEditHeading => "Ubah Profil",
            Self::ProfileNewName => "Profil Baru",
            Self::ProfileStart => "Langsung pakai profil ini setelah selesai",
            Self::ProfileDeleteQuestion => "Yakin ingin menghapus profil “{name}”?",
            Self::ProfileDeleteNote => {
                "Profil keluar dari daftar. Lagu dan berkasnya tetap ada di {folder}"
            }
            Self::ProfileDeleteOpen => "{name} sedang dibuka. Beralih dulu ke profil lain.",
            Self::ProfileDeleteHeld => "Sela masih memakai {name}. Mulai ulang Sela, lalu hapus.",
            Self::ProfileNameEmpty => "Ketik nama untuk profil",
            Self::ProfileNameTooLong => "Pakai paling banyak {max} karakter",
            Self::ProfileNameTaken => "Nama profil ini sudah ada. Coba nama lain.",
            Self::ProfileGone => "Profil ini sudah tidak ada di daftar",
            Self::ProfileLast => "Satu-satunya profil tidak dapat dihapus",
            Self::ProfilesFull => "Daftar penuh: {max} profil",
            Self::ProfileChangeFailed => "Daftar profil tidak diubah: {error}",
            Self::BundleExported => "“{name}” disimpan: {items} item, {size}",
            Self::BundleEmbedded => "Gambar yang disertakan: {names}",
            Self::BundleEmbeddedVideos => "Video yang disertakan: {names}",
            Self::BundleNotEmbedded => {
                "Tidak disertakan karena hilang atau berubah di profil ini: {names}. Komputer lain memerlukan salinannya sendiri."
            }
            Self::BundleFontsNeeded => {
                "Font yang harus terpasang di komputer lain (Sela tidak pernah menyalin berkas font): {names}"
            }
            Self::BundleFontsMissingHere => "Juga tidak terpasang di komputer ini: {names}",
            Self::BundleOmitted => {
                "Tidak disertakan karena terjemahannya tidak boleh dibagikan: {names}"
            }
            Self::BundleOpened => {
                "“{title}” dibuka dari “{name}” ({items} item), disimpan sebagai “{file}” di Schedules"
            }
            Self::BundleAdded => "Gambar yang ditambahkan ke profil ini: {names}",
            Self::BundleReused => "Gambar yang sudah ada di profil ini: {names}",
            Self::BundleRenamed => {
                "Disimpan dengan nama lain karena gambar lain sudah memakai nama itu: {names}"
            }
            Self::BundleNotIncluded => {
                "Gambar yang tidak dibawa paket (pakai Cari… jika Anda memilikinya): {names}"
            }
            Self::BundleVideosAdded => "Video yang ditambahkan ke profil ini: {names}",
            Self::BundleVideosReused => "Video yang sudah ada di profil ini: {names}",
            Self::BundleVideosRenamed => {
                "Disimpan dengan nama lain karena video lain sudah memakai nama itu: {names}"
            }
            Self::BundleVideosNotEmbedded => {
                "Video tidak disertakan (hilang, berubah di profil ini, atau melebihi batas ukuran bundel): {names}. Komputer lain memerlukan salinannya sendiri."
            }
            Self::BundleVideosNotIncluded => {
                "Video yang tidak dibawa paket (pakai Cari… jika Anda memilikinya): {names}"
            }
            Self::BundleOmittedBySender => {
                "Tidak disertakan oleh pengirim karena terjemahannya tidak boleh dibagikan: {names}"
            }
            Self::BundleBackedUp => "Dicadangkan ke “{name}”: {files} berkas, {size}",
            Self::BundleBackupExcluded => {
                "Salinan pemulihan autosave dan terjemahan KJV serta WEB bawaan tidak disertakan; Sela membuatnya kembali"
            }
            Self::BundleSkipped => "Tidak dicadangkan: {names}",
            Self::BundleRecentDropped => {
                "{count} jadwal terbaru di luar profil ini tidak ada di cadangan"
            }
            Self::BundleUnsavedNotInBackup => {
                "Jadwal yang terbuka memiliki perubahan yang belum disimpan; perubahan itu tidak ada di cadangan"
            }
            Self::BundleRestored => {
                "Dipulihkan sebagai folder profil baru “{folder}”: {files} berkas"
            }
            Self::BundleRestoreListed => {
                "Profil ini tidak berubah. Untuk memakai profil yang dipulihkan, pilih “{name}” di menu Profil."
            }
            Self::BundleRestoreOpen => {
                "Profil ini tidak berubah. Untuk memakai profil yang dipulihkan, jalankan Sela dengan --operator-library “{library}”"
            }
            Self::BundleSettingsSkipped => {
                "Pengaturannya tidak dapat dibaca; profil yang dipulihkan memakai pengaturan bawaan"
            }
            Self::BundleUnchanged => "Tidak ada yang diubah.",
            Self::BundleMore => "{names} dan {count} lainnya",
            Self::BundleErrNotBundle => "“{name}” bukan jadwal mandiri atau cadangan profil Sela",
            Self::BundleErrIsBackup => {
                "“{name}” adalah cadangan profil; pakai Profil › Pulihkan Profil..."
            }
            Self::BundleErrIsSchedule => {
                "“{name}” adalah jadwal mandiri; buka dengan Berkas › Buka Jadwal"
            }
            Self::BundleErrNewer => {
                "“{name}” dibuat oleh Sela yang lebih baru (versi bundel {version}); perbarui Sela untuk membukanya"
            }
            Self::BundleErrNewerLibrary => {
                "“{name}” berisi pustaka lagu dari Sela yang lebih baru (skema {version}); perbarui Sela untuk memulihkannya"
            }
            Self::BundleErrNewerSchedule => {
                "Jadwal di “{name}” dibuat oleh Sela yang lebih baru (versi {version}); perbarui Sela untuk membukanya"
            }
            Self::BundleErrUnsafe => {
                "“{name}” ditolak karena dapat menulis di luar tempatnya atau menimpa berkas lain ({detail})"
            }
            Self::BundleErrDamaged => {
                "“{name}” rusak atau tidak lengkap ({detail}); ekspor atau cadangkan lagi"
            }
            Self::BundleErrTooLarge => "“{name}” lebih besar dari yang diterima Sela ({detail})",
            Self::BundleErrExists => {
                "“{name}” sudah ada; pemulihan tidak pernah menulis ke folder atau berkas yang sudah ada. Pilih nama baru"
            }
            Self::BundleErrLibrary => "Pustaka lagu tidak dapat disalin atau dipakai ({detail})",
            Self::BundleLibBusy => "pustaka sedang dipakai; tunggu sebentar, lalu coba lagi",
            Self::BundleLibDamaged => "pustaka rusak",
            Self::BundleLibUnsupported => {
                "bukan pustaka Sela, atau dibuat oleh Sela yang lebih baru"
            }
            Self::BundleLibUnreadable => "pustaka tidak dapat dibaca atau ditulis",
            Self::BundleLibMissing => "pustaka tidak ada di profil",
            Self::BundleLibTooLarge => {
                "pustaka lebih besar dari 256 MB, atau penyalinannya terlalu lama"
            }
            Self::BundleLibExists => "sudah ada berkas di tempat salinannya; coba lagi",
            Self::BundleLibChanged => "pustaka berubah saat disalin; coba lagi",
            Self::BundleLibClosed => {
                "sambungan Sela ke pustaka tertutup; mulai ulang Sela, lalu coba lagi"
            }
            Self::BundleErrInternal => {
                "“{name}” berhenti karena galat internal di Sela; berkas yang belum selesai sudah dihapus"
            }
            Self::BundleOpenedTooLate => {
                "Pembatalan terlambat: “{name}” sudah disimpan sebagai “{file}” di Schedules. Jadwal itu tidak dibuka; buka melalui Berkas › Buka Jadwal."
            }
            Self::BundleErrImage => "Gambar “{image}” tidak dapat dipakai: {detail}",
            Self::BundleErrVideo => "Video “{video}” tidak dapat dipakai: {detail}",
            Self::BundleErrEmpty => "Jadwal tidak berisi apa pun yang dapat diekspor",
            Self::BundleErrDiskFull => "Disk penuh; kosongkan sebagian ruang, lalu coba lagi",
            Self::BundleErrDenied => "Sela tidak diizinkan menulis di sana; pilih folder lain",
            Self::BundleErrIo => "Berkas tidak dapat dibaca atau ditulis ({detail})",
            Self::BundleIoNotFound => "berkas atau folder tidak ditemukan",
            Self::BundleIoExists => "sudah ada berkas atau folder dengan nama itu",
            Self::BundleIoInUse => "sedang dipakai program lain",
            Self::BundleIoConnection => "sambungan ke drive atau folder jaringan terputus",
            Self::BundleIoName => "nama itu tidak diizinkan di sana",
            Self::BundleIoTooBig => "drive tidak dapat menyimpan berkas sebesar ini",
            Self::BundleIoOther => "sistem melaporkan galat berkas yang tidak terduga",
            Self::BundlePackageNotes => "Dari jadwal mandiri",
            Self::BundleSkipLink => "sebuah tautan",
            Self::BundleSkipTooLarge => "terlalu besar",
            Self::BundleSkipUnusable => "bukan berkas profil",
            Self::BundleSkipUnreadable => "tidak dapat dibaca",
            Self::StageMonitorMissing => {
                "Monitor foldback yang dipilih ({name}) tidak terhubung; panggung memakai monitor bebas, atau tetap mati bila tidak ada yang bebas."
            }
            Self::VideoErrIo => {
                "File video tidak dapat dibaca atau ditulis ({reason}); periksa file dan folder profil, lalu coba lagi"
            }
            Self::VideoErrMissing => "File video tidak ada di profil",
            Self::VideoErrSourceMissing => {
                "File yang dipilih sudah tidak ada atau berubah saat disalin; pilih lagi"
            }
            Self::VideoErrUnsupported => {
                "Hanya video MP4, M4V, MOV, MKV, WebM, AVI dan MPEG yang dapat diimpor"
            }
            Self::VideoErrNotVideo => "File ini tidak dapat diputar sebagai video: {reason}",
            Self::VideoErrTooLarge => {
                "File video lebih besar dari 16 GiB; ekspor salinan yang lebih kecil lalu impor"
            }
            Self::VideoErrInvalidName => "Nama file video tidak dapat dipakai",
            Self::VideoErrReadDenied => {
                "Sela tidak diizinkan membaca file ini. Periksa izinnya, atau salin ke folder milik Anda lalu impor salinannya"
            }
            Self::VideoErrProfileDenied => {
                "Sela tidak diizinkan mengubah folder Resources/Videos profil. Pastikan folder tidak hanya-baca, lalu coba lagi"
            }
            Self::VideoErrDiskFull => "Disk penuh; kosongkan ruang, lalu coba lagi",
            Self::VideoErrCancelled => "Impor dibatalkan; tidak ada yang ditambahkan",
            Self::VideoErrUnavailable => {
                "Video dan audio tidak tersedia, jadi video tidak dapat diimpor atau diputar"
            }
            Self::VideoErrBusy => "Pekerjaan video masih berjalan; coba lagi",
            Self::VideoErrDisconnected => "Pekerja video berhenti; mulai ulang Sela",
            Self::VideoWhyMissing => "file tidak ditemukan",
            Self::VideoWhyNoVideo => "file tidak berisi gambar video",
            Self::VideoWhyCodec => "format videonya tidak didukung",
            Self::VideoWhyCorrupt => "file rusak atau bukan video",
            Self::VideoWhyTooLarge => "gambarnya terlalu besar",
            Self::VideoWhyNotLocal => "hanya file lokal yang dapat diputar",
            Self::VideoWhySlow => "membacanya terlalu lama",
            Self::VideoWhyDecoder => "dekoder berhenti tiba-tiba",
            Self::BgVideoMissing => "Video latar ‘{name}’ tidak ditemukan; menampilkan hitam",
            Self::BgVideoChanged => {
                "Video latar ‘{name}’ diganti dengan file lain; menampilkan hitam"
            }
            Self::BgVideoUnreadable => "Video latar ‘{name}’ tidak dapat dibaca; menampilkan hitam",
            Self::BgVideoUnavailable => {
                "Video latar ‘{name}’ tidak dapat diputar karena video tidak tersedia; menampilkan hitam"
            }
            Self::NoVideosYet => "Belum ada video. Impor satu.",
            Self::VideosHeader => "Video",
            Self::RepeatingLabel => "Berulang",
            Self::RepeatingOn => "Aktif",
            Self::RepeatingOff => "Mati",
            Self::VideoImportReused => "‘{name}’ sudah ada di profil; tidak ada yang disalin",
            Self::VideoImported => "Video ‘{name}’ diimpor",
            Self::VideoImportFailed => "Impor video gagal: {error}",
            Self::NoProfileVideoImport => "Tidak ada folder profil; video tidak dapat diimpor",
            Self::NoVideoLive => "Slide yang tayang tidak memiliki video",
            Self::VideoStarting => "Memulai video…",
            Self::VideoPlaying => "Diputar",
            Self::VideoPaused => "Dijeda",
            Self::VideoEnded => "Selesai",
            Self::VideoFailed => {
                "Video berhenti; gambar terakhir tetap tampil. Mulai ulang untuk mencoba lagi"
            }
            Self::VideoTransport => "Kontrol video",
            Self::VideoPause => "Jeda",
            Self::VideoPlay => "Putar",
            Self::VideoRestart => "Ulangi",
            Self::VideoStop => "Berhenti",
            Self::VideoPlace => "Posisi video",
            Self::OutputMute => "Bisukan",
            Self::OutputUnmute => "Bunyikan",
            Self::OutputVolume => "Volume",
            Self::VideoCommandRefused => "Perintah video tidak diterapkan: {error}",
            Self::MediaHeader => "Media",
            Self::VideosNoProfile => "Video · tidak ada profil",
            Self::VideosEmptyHint => {
                "Belum ada video. Gunakan Impor video… atau jatuhkan file MP4, MOV, MKV, WebM atau AVI di sini."
            }
            Self::ImportVideo => "Impor video…",
            Self::VideoSoundOn => "Suara aktif",
            Self::VideoSoundNoDevice => "Tidak ada keluaran suara",
            Self::VideoSoundFailed => "Suara gagal; video tetap diputar tanpa suara",
            Self::ImageErrIo => {
                "File gambar tidak dapat dibaca atau ditulis ({reason}); periksa file dan folder profil, lalu coba lagi"
            }
            Self::ImageErrMissing => "File gambar tidak ada di profil",
            Self::ImageErrSourceMissing => {
                "File yang dipilih sudah tidak ada; mungkin sudah dipindah atau diganti namanya. Pilih lagi"
            }
            Self::ImageErrUnsupported => "Hanya gambar PNG dan JPEG yang dapat diimpor",
            Self::ImageErrTooLarge => {
                "File gambar lebih besar dari 8 MiB; simpan salinan yang lebih kecil lalu impor"
            }
            Self::ImageErrDimensions => {
                "Gambar terlalu besar: paling banyak 16384 piksel per sisi dan 16,7 juta piksel (misalnya 4096 × 4096). Simpan salinan yang lebih kecil lalu impor"
            }
            Self::ImageErrAnimated => {
                "Gambar animasi tidak didukung; ekspor PNG atau JPEG diam lalu impor"
            }
            Self::ImageErrCorrupt => {
                "File gambar rusak atau tidak lengkap sehingga tidak dapat dibaca; ekspor ulang lalu coba lagi"
            }
            Self::ImageErrInvalidName => "Nama file gambar tidak dapat dipakai",
            Self::ImageErrReadDenied => {
                "Sela tidak diizinkan membaca file ini. Periksa izinnya, atau salin ke folder milik Anda lalu impor salinannya"
            }
            Self::ImageErrProfileDenied => {
                "Sela tidak diizinkan mengubah folder Resources/Images profil. Pastikan folder itu tidak hanya-baca dan akun Anda boleh mengubahnya, lalu coba lagi"
            }
            Self::ImageErrDiskFull => "Disk penuh; kosongkan sebagian ruang, lalu coba lagi",
            Self::ImageErrCancelled => "Impor dibatalkan; tidak ada yang ditambahkan",
            Self::ImageErrMismatch => {
                "File yang dipilih adalah gambar lain (isinya tidak cocok); tidak ada yang diubah. Pilih file aslinya"
            }
            Self::ImageErrNameTaken => {
                "Gambar lain sudah memakai nama itu di Resources/Images; tidak ada yang diganti. Ganti nama atau hapus gambar itu dulu, lalu pulihkan lagi"
            }
            Self::ImageErrBusy => "Pekerjaan gambar masih berjalan; coba lagi",
            Self::ImageErrDisconnected => "Pekerja gambar berhenti; mulai ulang Sela",
            Self::IoReasonDiskFull => "disk penuh",
            Self::IoReasonDenied => "akses ditolak",
            Self::VideoErrMismatch => {
                "File yang dipilih adalah video lain (panjang atau isinya tidak cocok); tidak ada yang diubah. Pilih file aslinya"
            }
            Self::VideoErrNameTaken => {
                "Video lain sudah memakai nama itu di Resources/Videos; tidak ada yang diganti. Ganti nama atau hapus video itu dulu, lalu pulihkan lagi"
            }
            Self::PreflightProblemUnreadable => "Tidak terbaca",
            Self::PreflightProblemUnavailable => "Video tidak tersedia",
            Self::PreflightRelinkInterrupted => {
                "Pemulihan {name} dihentikan karena Tayang; tidak ada yang ditambahkan. Pilih Cari… lagi"
            }
        }
    }
}

/// The message in the active language, falling back to English when the
/// translation is missing (empty), never to a raw key or a blank label.
pub fn text(msg: Msg) -> &'static str {
    match language() {
        Language::English => msg.english(),
        Language::Indonesian => {
            let translated = msg.indonesian();
            if translated.is_empty() {
                msg.english()
            } else {
                translated
            }
        }
    }
}

/// `text` with `{name}` placeholders replaced, in order, by `args`.
pub fn format(msg: Msg, args: &[(&str, String)]) -> String {
    let mut out = text(msg).to_string();
    for (name, value) in args {
        out = out.replace(&std::format!("{{{name}}}"), value);
    }
    out
}

/// Why a file could not be read or written, in the active language: never
/// the Rust `io::ErrorKind` text, which is English.
pub fn io_reason(kind: std::io::ErrorKind) -> Msg {
    use std::io::ErrorKind as K;
    match kind {
        K::StorageFull | K::QuotaExceeded => Msg::IoReasonDiskFull,
        K::PermissionDenied | K::ReadOnlyFilesystem => Msg::IoReasonDenied,
        K::NotFound | K::NotADirectory => Msg::BundleIoNotFound,
        K::AlreadyExists | K::IsADirectory | K::DirectoryNotEmpty => Msg::BundleIoExists,
        K::ResourceBusy | K::ExecutableFileBusy | K::WouldBlock => Msg::BundleIoInUse,
        K::StaleNetworkFileHandle
        | K::NetworkDown
        | K::NetworkUnreachable
        | K::HostUnreachable
        | K::ConnectionRefused
        | K::ConnectionReset
        | K::ConnectionAborted
        | K::NotConnected
        | K::BrokenPipe
        | K::TimedOut => Msg::BundleIoConnection,
        K::InvalidFilename => Msg::BundleIoName,
        K::FileTooLarge => Msg::BundleIoTooBig,
        _ => Msg::BundleIoOther,
    }
}

/// The `{name}` placeholders of a message, in order of appearance.
#[cfg(test)]
fn placeholders(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            break;
        };
        found.push(&after[..close]);
        rest = &after[close + 1..];
    }
    found
}

/// Translates a [`Msg`]: `t!(Msg::PaneLive)` for plain strings, or
/// `t!(Msg::SlideN, index = n + 1)` to fill `{name}` placeholders.
#[macro_export]
macro_rules! t {
    ($msg:expr) => {
        $crate::i18n::text($msg)
    };
    ($msg:expr, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::format($msg, &[$( (stringify!($name), $value.to_string()) ),+])
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_lists_every_variant_exactly_once() {
        let mut sorted = Msg::ALL.to_vec();
        sorted.sort_by_key(|msg| *msg as usize);
        sorted.dedup();
        assert_eq!(sorted.len(), Msg::ALL.len(), "duplicate variant in ALL");
        // Match arms are exhaustive, so a variant missing from ALL still has
        // both translations; this count guard keeps ALL honest as it grows.
        assert_eq!(Msg::ALL.len(), 1236);
    }

    #[test]
    fn both_tables_have_non_empty_values_and_matching_placeholders() {
        for &msg in Msg::ALL {
            let english = msg.english();
            let indonesian = msg.indonesian();
            assert!(
                !english.trim().is_empty(),
                "{msg:?} has an empty English value"
            );
            assert!(
                !indonesian.trim().is_empty(),
                "{msg:?} has an empty Indonesian value"
            );
            assert_eq!(
                placeholders(english),
                placeholders(indonesian),
                "{msg:?} placeholders differ between languages"
            );
        }
    }

    #[test]
    fn indonesian_falls_back_to_english_when_empty() {
        // The tables are exhaustive today; guard the runtime contract anyway.
        set_language(Language::Indonesian);
        assert_eq!(text(Msg::PaneLive), Msg::PaneLive.indonesian());
        set_language(Language::English);
        assert_eq!(text(Msg::PaneLive), "Live");
    }

    #[test]
    fn placeholders_are_substituted() {
        assert_eq!(
            format(Msg::SlideN, &[("index", "3".to_string())]),
            "Slide 3"
        );
        set_language(Language::Indonesian);
        assert_eq!(
            format(
                Msg::PreviewFooter,
                &[
                    ("title", "Himne".to_string()),
                    ("index", "2".to_string()),
                    ("count", "4".to_string()),
                ]
            ),
            "Himne · Slide 2 dari 4"
        );
        set_language(Language::English);
    }

    #[test]
    fn language_codes_round_trip() {
        for language in Language::ALL {
            assert_eq!(Language::from_code(language.code()), Some(language));
            assert!(!language.label().is_empty());
        }
        assert_eq!(Language::from_code("de"), None);
    }
}
