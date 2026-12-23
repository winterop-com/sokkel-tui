//! sokkel's design system drawn in a terminal with ratatui.
//!
//! The counterpart of sokkel-ui (`@winterop-com/sokkel-ui`) and sokkel-egui (`sokkel-egui`): the same
//! contract, sokkel-design, drawn in cells. The foundations every part reads:
//! - [`tokens`]: sokkel-design's resolved file, embedded.
//! - [`look`]: a theme, scheme, density, color depth and character set, and the paints drawn in it.
//! - [`text`]: text roles as a cell can show them, and text measured in cells.
//! - [`cells`]: px in columns and rows, and the breakpoints in columns.
//! - [`time_zone`]: a time zone by its IANA name, the system's own, or a fixed offset.
//! - [`glyphs`]: the glyphs the parts draw, in Unicode and in ASCII.
//! - [`keys`]: keys as the parts read them.
//! - [`focus`]: which stop has focus, how it was reached, and the layers that hold it.
//! - [`shortcuts`]: the app's keys, matched by the character they type.
//! - [`snapshot`]: a buffer as SVG and as text.
//!
//! The runtime: [`app`], one screen ([`app::run`]) or an app in sokkel's frame
//! ([`app::run_shell`]), the palette, the settings, the drawer and the mouse kept for it.
//!
//! The parts, each from its spec in sokkel-design's `parts/` (`docs/plan.md`):
//! - [`button`]: [`Button`], with words, an icon and words, or an icon alone.
//! - [`text_field`]: [`TextField`], the field frame around a one-line input.
//! - [`page_state`]: [`PageState`], a read that is loading, failed or empty.
//! - [`page_header`]: [`PageHeader`], a page's head.
//! - [`section`]: [`Section`], a titled part of a page.
//! - [`table`]: [`Table`], the one table.
//! - [`toast`]: [`Toaster`] and [`ToastStack`], short notes over the page's end corner.
//! - [`rail`], [`top_bar`], [`status_line`]: the frame's parts, and [`shell`] where they go;
//!   [`sub_nav`] ([`SubNav`]), the second column beside the rail.
//! - [`dialog`], [`menu`], [`select`]: the overlays, over the popup [`popup`] they share.
//! - [`banner`]: [`Banner`], a state that holds, across the top of the content.
//! - [`side_panel`]: [`SidePanel`], the side panel's head (its tabs or its title) and its sizes, and
//!   [`PanelStrip`], its tabs at the window's foot below md.
//! - [`dashboard`]: the dashboard grid, [`DashboardPanel`], [`StatPanel`], [`TimeSeriesPanel`],
//!   [`ChartPanel`] (the chart's other kinds in cells, proposal c36) and [`BarGauge`];
//!   [`dashboard_row`] ([`DashboardRow`]), a collapsible group of panels, and [`variables_bar`]
//!   ([`VariablesBar`]), the dashboard's variables across its top;
//!   [`dashboard_arrange`]: an arranged grid's palette ([`WidgetPalette`]), its end
//!   ([`EndZone`]), each place's outline, the aim of a carried panel or widget
//!   ([`ArrangeCarry`]), and edit mode ([`DashboardEdit`]).
//! - [`time_range_picker`]: [`TimeRangePicker`], the range a dashboard covers: presets beside a
//!   calendar for a custom span.
//! - [`prompt`]: [`Prompt`], a dialog asking for one value.
//! - [`palette`]: the command palette; [`settings`]: the settings dialog.
//! - [`badge`] ([`Badge`]), [`chip`] ([`Chip`]), [`stat`] ([`Stat`]), [`group_label`]
//!   ([`GroupLabel`]), [`unfoldable`] ([`Unfoldable`]), [`choice_list`] ([`ChoiceList`]),
//!   [`description_list`] ([`DescriptionList`]), [`issue_count`] ([`IssueCount`]), [`api_link`]
//!   ([`ApiLink`]) and [`problem`] ([`Problem`]): simple parts, read in cells as proposal c11 says.
//! - In preview: [`meter`] ([`Meter`]), [`rating`] ([`Rating`]), [`tags_field`] ([`TagsField`]) and
//!   [`notification_inbox`] ([`NotificationInbox`]).
//! - The inspector's, in preview: [`segmented`] ([`Segmented`]), [`number_field`]
//!   ([`NumberField`]), [`slider_field`] ([`SliderField`]), [`vector_field`] ([`VectorField`]),
//!   [`reference_field`] ([`ReferenceField`]), [`property_row`] ([`PropertyGroup`],
//!   [`PropertyRow`]) and [`component_section`] ([`ComponentSection`]); the [`switch`]
//!   ([`Switch`], [`SwitchField`]) and the [`schema_form`] ([`SchemaForm`]) drawn from them.
//! - More fields: [`yes_no_field`], [`time_field`], [`date_field`], [`computed_field`],
//!   [`secret_field`], [`color_field`], [`repeated_group`], [`period_picker`], [`tree_select`] and
//!   [`code_editor`].
//! - Money, in preview: [`money`] ([`Money`], and [`MoneyStyle`], the sums the money parts write
//!   in a [`MoneyLocale`]), [`money_field`] ([`MoneyField`]), [`money_choice_field`]
//!   ([`MoneyChoiceField`]) and [`line_items`] ([`LineItems`]).
//! - [`tree`] ([`Tree`]), a hierarchy opened a level at a time, in preview.
//! - [`asset_grid`] ([`AssetGrid`], [`AssetTile`]), a project's assets as tiles or a list, in
//!   preview.
//! - [`dock_layout`] ([`DockLayout`]), an editor's panes around its documents, in preview.
//! - Content: [`markdown_view`] ([`MarkdownView`], over a [`markdown_tree`] [`MarkdownTree`]),
//!   [`json_tree`] ([`JsonTree`]), [`letter`] ([`Letter`]), [`item_card`] ([`ItemCard`]),
//!   [`task_card`] ([`TaskCard`]), [`sortable_grid`] ([`SortableGrid`]) and [`board_item_panel`]
//!   ([`BoardItemPanel`]).
//! - The ops parts: [`alert_ticker`] ([`AlertTicker`]), [`status_wall`] ([`StatusWall`]),
//!   [`server_menu`] ([`ServerMenu`]), [`run_timeline`] ([`RunTimeline`]), [`freshness`]
//!   ([`Freshness`]) and [`tour`] ([`Tour`]); [`kiosk`] ([`Kiosk`]), the wall's frame they stand in.
//! - Chat and call: [`emoji_picker`] ([`EmojiPicker`]), [`reaction_bar`] ([`ReactionBar`],
//!   [`ReactionChips`]), [`composer`] ([`Composer`]), [`message_composer`] ([`MessageComposer`]),
//!   the [`mention_list`] both composers share ([`Mentions`]), [`call_bar`] ([`CallBar`]),
//!   [`call_tile`] ([`CallTile`]) and [`call_stage`] ([`CallStage`]).
//! - The calendar's, in preview: [`agenda`] ([`Agenda`]), [`repeat_field`] ([`RepeatField`]) and
//!   [`series_scope_dialog`] ([`SeriesScopeDialog`]).
//! - The code and time parts, in preview: [`one_time_code_field`] ([`OneTimeCodeField`]),
//!   [`phone_number`] ([`PhoneNumber`]), [`code_readout`] ([`CodeReadout`]) and [`countdown`]
//!   ([`Countdown`]); [`shell_panel`] ([`ShellPanel`]), a screen's side panel handed to the frame.
//! - The map's: [`map`] (the [`MapView`] projection the layers share, over the app's own map),
//!   [`map_controls`] (compass, coordinates, follow, go-to, ruler), [`map_layers`] (tracks,
//!   coverage, links, zones), [`map_tools`] (note, layer toggle, place search and area, in
//!   preview), [`track`] (glyph, card, roster) and [`playback_timeline`].
//! - The video parts, over the app's own pictures (proposal c10, principle 21): [`detections`]
//!   (detections, spans, the picture handed back), [`detection_timeline`]
//!   ([`DetectionTimeline`]), [`camera_control`] ([`CameraControl`]), [`detection_overlay`]
//!   ([`DetectionOverlay`]), [`video_follow`] ([`VideoFollow`]), [`camera_wall`] ([`CameraWall`])
//!   [`detection_gallery`] ([`DetectionGallery`]) and [`picture_zones`] ([`PictureZones`]).
//! - The presentation parts, in preview (proposals c109 to c114): [`slide`] (the stage, its
//!   canvas and [`Slide`], a free slide), [`kicker`] ([`Kicker`]), [`title_slide`]
//!   ([`TitleSlide`]), [`statement_slide`] ([`StatementSlide`]), [`steps_slide`] ([`StepsSlide`]),
//!   [`comparison_slide`] ([`ComparisonSlide`]), [`quote_slide`] ([`QuoteSlide`]),
//!   [`picture_slide`] ([`PictureSlide`]), the overlays over a picture [`lower_third`]
//!   ([`LowerThird`]) and [`chapter_badge`] ([`ChapterBadge`]), [`deck`] ([`Deck`]) and
//!   [`deck_player`] ([`DeckPlayer`]), a deck following the app's narration.

pub mod agenda;
pub mod alert_ticker;
pub mod api_link;
pub mod app;
pub mod asset_grid;
pub mod badge;
pub mod banner;
pub mod board;
pub mod board_item_panel;
pub mod button;
pub mod call_bar;
pub mod call_stage;
pub mod call_tile;
pub mod camera_control;
pub mod camera_wall;
pub mod cells;
pub mod chapter_badge;
mod chat;
pub mod checkbox_field;
pub mod chip;
pub mod choice_list;
pub mod clip_timeline;
pub mod code_editor;
pub mod code_readout;
pub mod color_field;
pub mod comparison_slide;
pub mod component_section;
pub mod composer;
pub mod computed_field;
pub mod countdown;
pub mod dashboard;
pub mod dashboard_arrange;
pub mod dashboard_row;
pub mod date_field;
pub mod deck;
pub mod deck_player;
pub mod departure_board;
pub mod description_list;
pub mod detail_pane;
pub mod detection_gallery;
pub mod detection_overlay;
pub mod detection_timeline;
pub mod detections;
pub mod dialog;
pub mod dock_layout;
pub mod emoji_picker;
mod field_frame;
pub mod filter_bar;
pub mod filter_chip;
pub mod focus;
pub mod freshness;
pub mod glyphs;
pub mod group_label;
pub mod issue_count;
pub mod item_card;
pub mod json_tree;
pub mod keys;
pub mod kicker;
pub mod kiosk;
pub mod letter;
pub mod line_badge;
pub mod line_items;
pub mod look;
pub mod lower_third;
pub mod map;
pub mod map_controls;
pub mod map_layers;
pub mod map_tools;
mod markdown_html;
pub mod markdown_tree;
pub mod markdown_view;
pub mod mention_list;
pub mod menu;
pub mod message_composer;
pub mod meter;
pub mod money;
pub mod money_choice_field;
pub mod money_field;
pub mod notification_inbox;
pub mod number_field;
pub mod one_time_code_field;
pub mod page_header;
pub mod page_state;
pub mod palette;
pub mod pane_tabs;
pub mod period_picker;
pub mod phone_number;
pub mod picture_slide;
pub mod picture_zones;
pub mod playback_timeline;
pub mod popup;
pub mod problem;
pub mod progress_cell;
pub mod prompt;
pub mod property_row;
pub mod quote_slide;
pub mod rail;
pub mod rating;
pub mod reaction_bar;
pub mod reference_field;
pub mod refresh_control;
pub mod repeat_field;
pub mod repeated_group;
pub mod run_timeline;
pub mod schema_form;
pub mod scroll;
pub mod secret_field;
pub mod section;
pub mod segmented;
pub mod select;
pub mod series_scope_dialog;
pub mod server_menu;
pub mod service_notice;
pub mod settings;
pub mod shell;
pub mod shell_panel;
pub mod shortcuts;
pub mod side_panel;
pub mod slide;
pub mod slider_field;
pub mod snapshot;
pub mod sortable_grid;
pub mod stat;
pub mod statement_slide;
pub mod status;
pub mod status_line;
pub mod status_wall;
pub mod steps_slide;
pub mod sub_nav;
pub mod swatch_picker;
pub mod switch;
pub mod table;
pub mod tags_field;
pub mod task_card;
pub mod text;
pub mod text_field;
pub mod time_field;
pub mod time_range_picker;
pub mod time_zone;
pub mod title_slide;
pub mod toast;
pub mod tokens;
pub mod top_bar;
pub mod tour;
pub mod track;
pub mod tree;
pub mod tree_select;
pub mod unfoldable;
pub mod variables_bar;
pub mod vector_field;
pub mod video_follow;
pub mod yes_no_field;

pub use agenda::{Agenda, AgendaEvent, AgendaItem, AgendaState, AgendaTime, AgendaWords, EmptyDays};
pub use alert_ticker::{Alert, AlertTicker, TickerEvent, TickerState, TickerWords};
pub use api_link::{ApiLink, ApiLinkEvent, ApiLinkWords, ApiPart};
pub use asset_grid::{
    Asset, AssetEvent, AssetFocus, AssetGrid, AssetGridLayout, AssetGridState, AssetKind, AssetTile, AssetView,
    AssetWords,
};
pub use badge::{Badge, BadgeVariant};
pub use banner::{Banner, BannerHit, BannerLayout, BannerTone, BannerWords};
pub use board::{
    Board, BoardColumn, BoardEvent, BoardFocus, BoardItem, BoardLabel, BoardLane, BoardLayout, BoardMove, BoardState,
    BoardWords, BoardZone,
};
pub use board_item_panel::{ActivityEvent, BoardItemEvent, BoardItemPanel, BoardItemWords, ChecklistStep};
pub use button::{Button, ButtonGroup, ButtonSize, ButtonVariant, IconPlace, Tip};
pub use call_bar::{
    CallBar, CallBarItem, CallBarState, CallBarWords, CallControl, CallEvent, CallMenu, CallPlacement, CallShortcut,
    Device, DeviceKind, DeviceList,
};
pub use call_stage::{CallStage, CallStageWords};
pub use call_tile::{CallTile, CallTileWords};
pub use camera_control::{
    CameraControl, CameraControlState, CameraControlWords, CameraEvent, CameraFocus, CameraHeld, CameraPreset,
};
pub use camera_wall::{
    Camera, CameraFact, CameraState, CameraWall, CameraWallEvent, CameraWallState, CameraWallWords, WallMin,
};
pub use chapter_badge::{
    ChapterBadge, ChapterBadgeWords, ChapterSegment, MediaChapter, chapter_index, chapter_segments,
};
pub use checkbox_field::{Checkbox, CheckboxField, CheckboxList, CheckboxTone, Quiet};
pub use chip::{Chip, ChipEvent, ChipFace, ChipHue, ChipPart, ChipSize, ChipTone, ChipWords, Kind};
pub use choice_list::{ChoiceList, ChoiceOption};
pub use clip_timeline::{
    Arrival, ArrivalPlace, Clip, ClipAccepts, ClipChange, ClipColor, ClipDrop, ClipFocus, ClipTimeline,
    ClipTimelineEvent, ClipTimelineState, ClipTimelineWords, ClipTrack, ClipTrackKind, Grip, TrackToggle,
};
pub use code_editor::{
    ActiveLine, CodeEditor, CodeEditorWords, CodeSchemaWords, Completion, CompletionKind, EditorEvent, EditorState,
    EditorVariant, FindFocus, HOVER_MS, JSON_SCHEMA_2020_12_ID, LARGE_DOCUMENT, Language, Mark, MarkTone, READ_MS,
    RESOLVE_MS, Reveal, SharedDocument, WikiLink, YamlVersion, json_schema_2020_12,
};
pub use code_readout::{
    CodeReadout, CodeReadoutEvent, CodeReadoutWords, CodeSize, CodeVariant, code_chunks, spoken_code,
};
pub use color_field::{ColorEvent, ColorField, ColorFocus, ColorPicker, ColorState, ColorWords};
pub use comparison_slide::{ComparisonSlide, ComparisonSlideWords};
pub use component_section::{ComponentSection, ComponentWords, SectionEvent, SectionFocus, SectionState};
pub use composer::{
    Attachment, AttachmentKind, Composer, ComposerContext, ComposerEvent, ComposerFocus, ComposerHit, ComposerLayout,
    ComposerState, ComposerWords, Dictation, DictationPhase, DictationProblem, DictationWords,
};
pub use computed_field::{ComputedField, ComputedWords};
pub use countdown::{
    Countdown, CountdownShape, CountdownState, CountdownTone, CountdownWords, countdown_at, countdown_ms,
    countdown_text,
};
pub use dashboard::{
    ArrangeWords, Arranged, BarGauge, Bins, Candle, ChartBand, ChartKind, ChartLayer, ChartLine, ChartMark, ChartPanel,
    ChartWords, ChartZoom, ColorMode, DashboardPanel, FigureFormat, Fill, FirstRow, GaugeBar, GaugePanel, HeatmapPanel,
    Legend, LinkedPanel, PanelEvent, PanelFigure, PanelLayout, PanelRead, PanelTool, PanelWords, Points, Series, Span,
    StatPanel, Threshold, TimeSeriesPanel, ZoomEnd, ZoomGrab,
};
pub use dashboard_arrange::{
    Aim, ArrangeCarry, ArrangeCarryEvent, ArrangeEditWords, Carried, DashboardEdit, EditAction, EndZone, PaletteWidget,
    WidgetPalette, WidgetPaletteEvent,
};
pub use dashboard_row::{DashboardRow, DashboardRowLayout, DashboardRowWords};
pub use date_field::{Calendar, CalendarHit, DateEvent, DateField, DateFocus, DateState, DateWords, Day};
pub use deck::{
    Deck, DeckAction, DeckCaption, DeckCue, DeckEvent, DeckSlide, DeckState, DeckStop, DeckView, DeckWords, caption_at,
    clamp_stop, cue_at, cue_seek, deck_key_action, deck_stops, move_stop, stop_index,
};
pub use deck_player::{DeckPlayer, DeckPlayerState, DeckPlayerWords};
pub use departure_board::{BoardSize, Departure, DepartureBoard, DepartureBoardWords, DepartureStatus, DepartureTone};
pub use description_list::{DescriptionItem, DescriptionList, ListLayout, ListSize, TermWidth};
pub use detail_pane::{DetailLayout, DetailPane, PaneSection};
pub use detection_gallery::{
    DetectionGallery, DetectionGalleryWords, GalleryEvent, GalleryMin, GalleryState, Sighting,
};
pub use detection_overlay::{DetectionOverlay, DetectionOverlayWords, MarkLook, OverlayEvent, OverlayState};
pub use detection_timeline::{
    DetectionTimeline, DetectionTimelineEvent, DetectionTimelineFocus, DetectionTimelineState, DetectionTimelineWords,
};
pub use detections::{Detection, DetectionSpan, Picture, Sample, Share};
pub use dialog::{Confirm, Dialog, DialogEvent, DialogFocus, DialogLayout, DialogWidth, DialogWords};
pub use dock_layout::{
    BottomSpan, Carry, DockAction, DockAreas, DockEvent, DockFocus, DockLayout, DockPane, DockPanel, DockSide,
    DockState, DockTarget, DockValue, DockWords,
};
pub use emoji_picker::{
    Emoji, EmojiGroup, EmojiGroupKind, EmojiPicker, EmojiWords, PickerEvent, PickerFocus, PickerHit, PickerState,
};
pub use filter_bar::{
    Filter, FilterBar, FilterBarEvent, FilterBarState, FilterBarWords, FilterField, FilterKind, FilterMenu,
    FilterOperator, FilterOption, FilterStop,
};
pub use filter_chip::{ChipOrder, FilterChip, FilterChipEvent, FilterChipPart, FilterChipState, FilterChipWords};
pub use focus::{Focus, FocusId, InputKind};
pub use freshness::{Freshness, FreshnessState, FreshnessWords};
pub use glyphs::Charset;
pub use group_label::GroupLabel;
pub use issue_count::{IssueCount, IssueCountEvent, IssueCountState, IssueCountWords, IssueEntry, IssueList};
pub use item_card::{CardEvent, CardFocus, CardLayout, CardStatus, ItemCard, ItemCardWords};
pub use json_tree::{JsonPath, JsonTree, JsonTreeEvent, JsonTreeState, JsonTreeWords};
pub use keys::{
    CarryEvent, DOUBLE_CLICK_MS, DragData, Held, Key, KeyCarry, KeyPress, Pointer, PointerKind, PointerReader,
    carried_to,
};
pub use kicker::Kicker;
pub use kiosk::{AsideWidth, Kiosk, KioskEvent, KioskLayout, KioskPiece, KioskScale, KioskState};
pub use letter::{Letter, LetterLayout, LetterWords};
pub use line_badge::{LineBadge, LineSize, TransitLine};
pub use line_items::{LineItem, LineItems, LineItemsWords};
pub use look::{Depth, Look, Rgba};
pub use lower_third::{LowerThird, OverlaySize, OverlayTone, in_span};
pub use map::{Affiliation, Corner, LonLat, MapView, TrackKind, TrackWords, Unit};
pub use map_controls::{
    CompassEvent, CompassWords, CoordinateFormat, CoordinatesWords, FollowEvent, FollowWords, GoToEvent, GoToFocus,
    GoToState, GoToWords, MapCompass, MapCoordinates, MapFollow, MapGoTo, MapRuler, Measure, RulerEvent, RulerState,
    RulerWords, parse_position,
};
pub use map_layers::{
    Cluster, Cone, CoverageLayer, Dash, Flow, Link, LinkLayer, LinkPath, LinkWords, MapPick, MapTone, RangeRings,
    Sweep, Track, TrackLayer, TrackMotion, Zone, ZoneFill, ZoneLayer,
};
pub use map_tools::{
    AreaFocus, AreaHandle, AreaShape, Bounds, DrawnArea, MapArea, MapAreaEvent, MapAreaState, MapAreaWords,
    MapLayerToggle, MapNote, MapPlace, MapSearch, MapSearchAnswer, MapSearchEvent, MapSearchState, MapSearchWords,
};
pub use markdown_tree::{Block, BlockLines, CalloutKind, EmbedKind, Footnote, Inline, ListItem, MarkdownTree};
pub use markdown_view::{
    FrontmatterMode, InlineCode, LinkLabel, MarkdownEvent, MarkdownScale, MarkdownState, MarkdownView, MarkdownWords,
    MeasureAlign, Slot,
};
pub use mention_list::{
    MentionPerson, MentionState, MentionWords, Mentions, insert_mention, match_people, mention_query, mentions_in,
};
pub use menu::{DropdownMenu, MenuEvent, MenuState};
pub use message_composer::{
    CodeLanguage, ComposerMode, MessageComposer, MessageEvent, MessageFile, MessageFormat, MessageMenu, MessageState,
    MessageStop, MessageWords, ScheduleTime,
};
pub use meter::{Meter, MeterState, Optimum};
pub use money::{MINUS, Money, MoneyDisplay, MoneyLocale, MoneySign, MoneyStyle, MoneyWords, currency_exponent};
pub use money_choice_field::{
    MoneyChoiceEvent, MoneyChoiceField, MoneyChoiceFocus, MoneyChoiceState, MoneyChoiceWords,
};
pub use money_field::{MoneyEvent, MoneyField};
pub use notification_inbox::{InboxEvent, InboxFocus, InboxState, InboxWords, Notice, NotificationInbox};
pub use number_field::{
    FieldSize, NumberEvent, NumberField, NumberFocus, NumberFormat, NumberHit, NumberState, NumberWords, read_number,
    step_number, write_number,
};
pub use one_time_code_field::{
    CodeCharacters, CodeIssuePlacement, OneTimeCodeEvent, OneTimeCodeField, OneTimeCodeFocus, OneTimeCodeState,
    code_from_paste, code_groups,
};
pub use page_header::{HeaderLayout, PageHeader, PageHeaderWords};
pub use page_state::{Outcome, PageState, PageStateWords, StateTone};
pub use palette::{
    Command, CommandGroup, CommandPalette, CommandTone, PaletteEvent, PaletteFilter, PaletteHit, PaletteState,
    PaletteWidth, PaletteWords,
};
pub use pane_tabs::{
    PaneAction, PaneEvent, PaneFocus, PaneHit, PaneSide, PaneSize, PaneTab, PaneTabs, PaneTabsLayout, PaneTabsState,
    PaneTabsWords,
};
pub use period_picker::{
    Period, PeriodEvent, PeriodFocus, PeriodList, PeriodPicker, PeriodState, PeriodType, PeriodWords,
};
pub use phone_number::{PhoneEvent, PhoneNumber, PhoneNumberWords, tel_href};
pub use picture_slide::{PictureFit, PictureSlide};
pub use picture_zones::{
    PicturePoint, PictureZone, PictureZones, PictureZonesEvent, PictureZonesState, PictureZonesWords, ZoneKind,
    ZoneTone, ZonesFocus,
};
pub use playback_timeline::{PlaybackEvent, PlaybackFocus, PlaybackState, PlaybackTimeline, PlaybackWords};
pub use popup::{Item, MenuAlign, PopupRow};
pub use problem::{Problem, ProblemTone, ProblemWords};
pub use progress_cell::{
    ProgressCell, ProgressState, ProgressTone, ProgressWords, progress_count_chars, progress_done, progress_share,
};
pub use prompt::{Prompt, PromptEvent, PromptFocus, PromptState, PromptWords};
pub use property_row::{PropertyGroup, PropertyRow, RowEvent};
pub use quote_slide::QuoteSlide;
pub use rail::{
    BodyPlaces, Rail, RailActiveStyle, RailBody, RailEntry, RailFolds, RailFoot, RailFootItem, RailGroup, RailLayout,
    RailMove, RailTitleStyle, RailView, RailWords,
};
pub use rating::{Rating, RatingWords};
pub use reaction_bar::{
    ChipsEvent, ChipsState, Reaction, ReactionBar, ReactionChip, ReactionChips, ReactionEvent, ReactionSize,
    ReactionState, ReactionWords, quick_reactions,
};
pub use reference_field::{
    Reference, ReferenceAnswer, ReferenceEvent, ReferenceField, ReferenceFocus, ReferenceState, ReferenceWords,
};
pub use refresh_control::{REFRESH_INTERVALS, RefreshControl, RefreshEvent, RefreshFocus, RefreshState, RefreshWords};
pub use repeat_field::{
    Frequency, RepeatEnd, RepeatEvent, RepeatField, RepeatRule, RepeatState, RepeatStop, RepeatWords,
};
pub use repeated_group::{RepeatedEvent, RepeatedFocus, RepeatedGroup, RepeatedState, RepeatedWords};
pub use run_timeline::{
    RunTimeline, TimelineEvent, TimelineFocus, TimelineLane, TimelineRun, TimelineState, TimelineWords, format_shift,
};
pub use schema_form::{
    OwnField, SchemaField, SchemaForm, SchemaFormEvent, SchemaFormLayout, SchemaFormState, SchemaFormWords,
    SchemaIssue, SchemaIssueWords,
};
pub use scroll::Scroll;
pub use secret_field::{SecretEvent, SecretField, SecretFocus, SecretState, SecretWords};
pub use section::{Section, SectionTone, SectionVariant};
pub use segmented::{
    Segment, Segmented, SegmentedEvent, SegmentedOptionWidth, SegmentedSize, SegmentedState, SegmentedVariant,
};
pub use select::{Select, SelectEvent, SelectOption, SelectState, SelectVariant};
pub use series_scope_dialog::{
    SeriesAction, SeriesScope, SeriesScopeDialog, SeriesScopeEvent, SeriesScopeFocus, SeriesScopeState,
    SeriesScopeWords,
};
pub use server_menu::{OwnState, ServerCheck, ServerEvent, ServerMenu, ServerMenuState, ServerState, ServerWords};
pub use service_notice::{
    NoticeEvent, NoticeKind, NoticeLayout, NoticeLink, NoticePart, ServiceNotice, ServiceNoticeWords,
};
pub use settings::{
    Choice, Setting, SettingsDialog, SettingsEvent, SettingsFocus, SettingsGroup, SettingsLayout, SettingsSection,
    SettingsState, SettingsWords,
};
pub use shell::{RailMode, Shell, ShellEvent, ShellLayout, ShellState, ShellWords};
pub use shell_panel::{ShellPanel, ShellPanelWords};
pub use shortcuts::{Binding, KeyContext, Keys, ShortcutWords, Shortcuts};
pub use side_panel::{
    PanelSide, PanelStrip, PanelTab, SidePanel, SidePanelEvent, SidePanelHit, SidePanelLayout, SidePanelWords, SoleTab,
};
pub use slide::{Canvas, Slide, SlideBody, SlideContent, SlideStep, stage_rect};
pub use slider_field::{SliderEvent, SliderField, SliderFocus, SliderState};
pub use sortable_grid::{
    SortCell, SortEvent, SortHandle, SortState, SortableGrid, SortableWords, move_item, move_span, moved_index,
};
pub use stat::{Direction, Stat, StatSize, StatVariant};
pub use statement_slide::StatementSlide;
pub use status::Status;
pub use status_line::{Fact, NoteTone, ServerFact, StatusLine};
pub use status_wall::{StatusTile, StatusWall, TileSize, WallEvent, WallState, WallStatus, WallWords};
pub use steps_slide::{StepState, StepsLater, StepsSlide, step_states};
pub use sub_nav::{SubNav, SubNavEvent, SubNavFrom, SubNavLayout, SubNavState, SubNavWords};
pub use swatch_picker::{Swatch, SwatchEvent, SwatchPicker, SwatchSize, SwatchState};
pub use switch::{Switch, SwitchField, SwitchSize, SwitchWords};
pub use table::{
    ActionButton, Align, BarStop, Cell, CellValue, Column, ColumnWidth, InlineAction, InlineActions, Row, RowAction,
    RowTone, SortDir, StackPlace, StatusTone, Table, TableBar, TableEvent, TableHit, TableState, TableVariant,
    TableView, TableWords,
};
pub use tags_field::{Refusal, SuggestionList, TagsEvent, TagsField, TagsState, TagsWords};
pub use task_card::{TaskAction, TaskCard, TaskCardWords, TaskEvent, TaskState};
pub use text::{Cut, Plural, TextRole};
pub use text_field::{
    FieldEvent, FieldFocus, FieldState, FieldWords, Issue, IssuePlacement, RequiredMark, TextField, Tone,
};
pub use time_field::{Clock, TimeEvent, TimeField, TimeFocus, TimeList, TimeState, TimeWords};
pub use time_range_picker::{
    Moment, RangeFocus, RangeHover, RangeLimits, RangePreset, TimeRangeEvent, TimeRangePicker, TimeRangeState,
    TimeRangeValue, TimeRangeWords,
};
pub use time_zone::TimeZone;
pub use title_slide::TitleSlide;
pub use toast::{Toast, ToastEvent, ToastFocus, ToastPlace, ToastPriority, ToastStack, ToastType, ToastWords, Toaster};
pub use tokens::{Density, Scheme};
pub use top_bar::{TopBar, TopBarFocus, TopBarLayout, TopBarWords};
pub use tour::{Tour, TourEvent, TourFocus, TourSide, TourState, TourStep, TourWords};
pub use track::{
    RosterEvent, RosterFocus, RosterLine, RosterSort, RosterState, RosterWords, TrackCard, TrackCardEvent,
    TrackCardFocus, TrackCardWords, TrackEntry, TrackFlag, TrackGlyph, TrackRoster,
};
pub use tree::{
    RowToggle, TREE_OPEN_AFTER_MS, Tree, TreeChoosing, TreeDropAt, TreeDropPart, TreeOrder, TreeSearch, TreeSelection,
    TreeViewEvent, TreeViewFocus, TreeViewState, TreeViewWords, cut_label, label_tail, move_tree_node,
};
pub use tree_select::{LevelLoad, TreeEvent, TreeFocus, TreeNode, TreePopup, TreeSelect, TreeState, TreeWords};
pub use unfoldable::Unfoldable;
pub use variables_bar::{Variable, VariablesBar, VariablesEvent, VariablesLayout, VariablesState};
pub use vector_field::{VectorEvent, VectorField, VectorState, VectorWords};
pub use video_follow::{VideoFollow, VideoFollowEvent, VideoFollowState, VideoFollowWords};
pub use yes_no_field::{YesNoEvent, YesNoField, YesNoFocus, YesNoState, YesNoWords};
