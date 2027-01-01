import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import type { AppSettings, AttachmentStorageMode, FileTreeSortMode } from "./settings";
import { holdStartupReveal } from "./startupReveal";

export interface AppInfo {
	name: string;
	version: string;
	identifier: string;
}

export interface FrontendLogEntry {
	level: "error" | "warn";
	message: string;
}

export interface ReleaseChannelUpdate {
	rid: number;
	currentVersion: string;
	version: string;
	date?: string;
	body?: string;
	rawJson: Record<string, unknown>;
}

export type QuickSearchTarget = { kind: "note"; path: string } | { kind: "collection"; id: string };

interface SpaceInfo {
	root: string;
	schema_version: number;
	welcome_note_path?: string | null;
}

export interface FsEntry {
	name: string;
	rel_path: string;
	kind: "dir" | "file";
	is_markdown: boolean;
	created?: string | null;
	updated?: string | null;
}

export interface FsEntryList {
	files: FsEntry[];
	truncated: boolean;
}

export type AttachmentKind = "image" | "pdf" | "audio" | "video" | "document" | "archive";

export interface AttachmentEntry {
	rel_path: string;
	name: string;
	kind: AttachmentKind;
	size: number;
	referenced_by: string[];
}

export interface AttachmentScan {
	attachments: AttachmentEntry[];
}

export type AttachmentTrashSkip =
	| { kind: "missing"; path: string }
	| { kind: "referenced"; path: string }
	| { kind: "failed"; path: string; message: string };

export interface AttachmentTrashResult {
	trashed: string[];
	skipped: AttachmentTrashSkip[];
}

export interface LinkRewriteResult {
	changed_files: string[];
	changed_links: number;
	skipped_files: string[];
}

export interface FileTreeAppearance {
	color?: string | null;
	icon?: string | null;
}

export interface TagAppearance {
	icon?: string | null;
}

type PinnedFiles = string[];

export interface TextFileDoc {
	rel_path: string;
	text: string;
	etag: string;
	mtime_ms: number;
}

interface TextFileWriteResult {
	etag: string;
	mtime_ms: number;
}

export type ImportConflictPolicy = "keep_both" | "replace" | "skip";

export type SpaceImportResult =
	| {
			status: "conflicts";
			conflict_count: number;
	  }
	| {
			status: "imported";
			imported_count: number;
			markdown_paths: string[];
	  };

interface ExternalMarkdownDoc {
	path: string;
	text: string;
	etag: string;
	mtime_ms: number;
}

interface ExternalMarkdownWriteResult {
	etag: string;
	mtime_ms: number;
}

interface OpenOrCreateTextResult {
	created: boolean;
	mtime_ms: number;
}

interface TextFilePreviewDoc {
	rel_path: string;
	text: string;
	mtime_ms: number;
	truncated: boolean;
	bytes_read: number;
	total_bytes: number;
}

interface TextFilePreviewDocBatch {
	rel_path: string;
	text: string | null;
	mtime_ms: number | null;
	truncated: boolean | null;
	bytes_read: number | null;
	total_bytes: number | null;
	error: string | null;
}

interface SavedPastedImage {
	asset_rel_path: string;
	href: string;
}

export interface NoteProperty {
	key: string;
	kind: string;
	value_text: string | null;
	value_bool: boolean | null;
	value_list: string[];
}

export type NotePropertyEdit =
	| { type: "add"; property: NoteProperty }
	| { type: "set"; property: NoteProperty }
	| { type: "remove"; key: string }
	| { type: "rename"; from: string; to: string };

interface DatabaseSource {
	kind: "all_notes" | "folder" | "tag" | "search";
	value: string;
	recursive: boolean;
}

interface DatabaseNewNoteConfig {
	folder: string;
}

interface WorkspaceDatabaseGrouping {
	column_id: string;
	ascending: boolean;
}

interface DatabaseViewState {
	layout: "table" | "board";
	search?: string;
	board_group_by?: string | null;
	board_grouping?: WorkspaceDatabaseGrouping | null;
	board_lane_colors?: Record<string, string>;
	board_lane_order?: Record<string, string[]>;
	board_card_order?: Record<string, Record<string, string[]>>;
	board_card_fields?: string[];
}

export interface DatabaseColumn {
	id: string;
	type: "title" | "tags" | "path" | "folder" | "created" | "updated" | "linked_notes" | "property";
	label: string;
	icon?: string | null;
	width?: number | null;
	visible: boolean;
	property_key?: string | null;
	property_kind?: string | null;
}

export interface DatabaseSort {
	column_id: string;
	direction: "asc" | "desc";
}

export interface DatabaseFilter {
	column_id: string;
	operator:
		| "equals"
		| "not_equals"
		| "contains"
		| "not_contains"
		| "starts_with"
		| "ends_with"
		| "greater_than"
		| "less_than"
		| "is_empty"
		| "is_not_empty"
		| "is_true"
		| "is_false"
		| "tags_contains"
		| "any_of"
		| "none_of"
		| "within_last_7_days";
	value_text?: string | null;
	value_bool?: boolean | null;
	value_list: string[];
}

export interface DatabaseConfig {
	source: DatabaseSource;
	new_note: DatabaseNewNoteConfig;
	view: DatabaseViewState;
	columns: DatabaseColumn[];
	sorts: DatabaseSort[];
	filters: DatabaseFilter[];
}

export interface DatabaseCellValue {
	kind: string;
	value_text?: string | null;
	value_bool?: boolean | null;
	value_list: string[];
}

export interface DatabaseCreateRowInitialValue {
	column: DatabaseColumn;
	value: DatabaseCellValue;
}

export interface DatabaseRow {
	note_path: string;
	title: string;
	folder?: string;
	created: string;
	updated: string;
	preview?: string;
	tags: string[];
	linked_notes?: string[];
	properties: Record<string, DatabaseCellValue>;
}

interface WorkspaceDatabaseView {
	id: string;
	name: string;
	layout: "table" | "board";
	search?: string;
	icon?: string | null;
	color?: string | null;
	columns: DatabaseColumn[];
	sorts: DatabaseSort[];
	filters: DatabaseFilter[];
	grouping?: WorkspaceDatabaseGrouping | null;
	board_lane_colors?: Record<string, string>;
	board_lane_order?: Record<string, string[]>;
	board_card_order?: Record<string, Record<string, string[]>>;
	board_card_fields?: string[];
	created_at: string;
	updated_at: string;
}

interface WorkspaceDatabaseSchemaField {
	id: string;
	label: string;
	kind: string;
	property_key?: string | null;
	default_value?: DatabaseCellValue | null;
	relation_database_id?: string | null;
}

export interface WorkspaceDatabaseDefinition {
	id: string;
	name: string;
	icon?: string | null;
	color?: string | null;
	pinned: boolean;
	source: {
		kind: "all_notes" | "folder" | "tag" | "search";
		value: string;
		recursive: boolean;
	};
	new_note: DatabaseNewNoteConfig;
	schema: WorkspaceDatabaseSchemaField[];
	views: WorkspaceDatabaseView[];
	created_at: string;
	updated_at: string;
}

export interface WorkspaceDatabaseSummary {
	id: string;
	name: string;
	icon?: string | null;
	color?: string | null;
	pinned: boolean;
	source: DatabaseSource;
	view_count: number;
}

export interface WorkspaceDatabaseDocument {
	database: WorkspaceDatabaseDefinition;
	available_properties: DatabasePropertyOption[];
}

export interface WorkspaceDatabaseQueryResult {
	rows: DatabaseRow[];
	total_count: number;
	next_offset?: number | null;
	truncated: boolean;
}

export interface ArchivedPathLists {
	notes: string[];
	folders: string[];
}

export interface NoteBatchResult {
	changed_paths: string[];
	failures: { path: string; error: string }[];
}

interface StatusUsage {
	status_id: string;
	note_paths: string[];
	kept_views: string[];
}

export interface StatusReplaceUndo {
	notes: {
		path: string;
		fields: { key: string; previous: string; replacement: string }[];
	}[];
	databases: { previous: WorkspaceDatabaseDefinition; replaced_updated_at: string }[];
}

interface StatusReplaceResult {
	failures: NoteBatchResult["failures"];
	undo: StatusReplaceUndo;
}

interface StatusRestoreResult {
	restored_count: number;
	failures: NoteBatchResult["failures"];
	kept_collections: string[];
}

export interface WorkspaceDatabasePreviewContext {
	created: string;
	updated: string;
	line_count: number;
	backlinks: string[];
}

export interface DatabasePropertyOption {
	key: string;
	kind: string;
	count: number;
}

interface DatabaseCreateRowResult {
	note_path: string;
	row: DatabaseRow;
}

export interface SearchResult {
	id: string;
	title: string;
	snippet: string;
	score: number;
	match_index?: number | null;
	match_query?: string | null;
	line?: number | null;
}

export interface AllDocsItem {
	note_path: string;
	title: string;
	preview: string;
	updated: string;
	created: string;
	tags: string[];
	people?: string[];
	status?: string | null;
}

export interface NoteActivityItem {
	note_path: string;
	created: string;
	updated: string;
}

export interface CalendarDayActivity {
	date: string;
	hasDailyNote: boolean;
	hasCreated: boolean;
	hasEdited: boolean;
}

export interface CalendarDateNote {
	path: string;
	title: string;
	kinds: Array<"daily" | "created" | "edited">;
}

export type AppleCalendarAccess = "not_determined" | "granted" | "denied";

export interface AppleCalendar {
	id: string;
	title: string;
	account: string;
	color: string | null;
}

export interface AppleCalendarEventsRequest {
	start_ms: number;
	end_ms: number;
	hidden_calendar_ids: string[];
	include_all_day: boolean;
}

export interface AppleCalendarEvent {
	key: string;
	title: string;
	start_ms: number;
	end_ms: number;
	is_all_day: boolean;
	is_repeating: boolean;
	calendar_title: string;
	calendar_color: string | null;
	location: string | null;
	attendees: string[];
	invite_text: string | null;
	url: string | null;
}

export interface SearchAdvancedRequest {
	include_archived?: boolean;
	query?: string | null;
	tags?: string[];
	people?: string[];
	title_only?: boolean;
	tag_only?: boolean;
	limit?: number | null;
}

export interface BacklinkItem {
	id: string;
	title: string;
	updated: string;
}

export interface UnlinkedMention {
	source_id: string;
	source_title: string;
	start: number;
	end: number;
	text: string;
	context: string;
}

export interface UnlinkedMentionsResult {
	mentions: UnlinkedMention[];
}

export interface LinkUnlinkedMentionsResult {
	linked_count: number;
	skipped_count: number;
}

export interface NoteRelationship {
	from_id: string;
	field_key: string;
	to_id: string | null;
	to_title: string | null;
	target_title: string;
	ordinal: number;
}

interface LocalConnectionsNode {
	id: string;
	title: string;
	is_center: boolean;
}

interface LocalConnectionsEdge {
	source: string;
	target: string;
}

interface LocalConnectionsTagNode {
	id: string;
	title: string;
}

interface LocalConnectionsTagEdge {
	tag_id: string;
	note_id: string;
}

export interface LocalNoteConnections {
	center: LocalConnectionsNode;
	nodes: LocalConnectionsNode[];
	edges: LocalConnectionsEdge[];
	tags: LocalConnectionsTagNode[];
	tag_edges: LocalConnectionsTagEdge[];
}

export interface SpaceConnectionsNode {
	id: string;
	title: string;
}

export interface SpaceConnectionsEdge {
	from_id: string;
	to_id: string;
	kind: "link" | "relationship";
	weight: number;
}

export interface SpaceConnectionsTagNode {
	id: string;
	title: string;
	note_count: number;
}

export interface SpaceConnectionsTagEdge {
	tag_id: string;
	note_id: string;
}

export interface SpaceConnections {
	nodes: SpaceConnectionsNode[];
	edges: SpaceConnectionsEdge[];
	tags: SpaceConnectionsTagNode[];
	tag_edges: SpaceConnectionsTagEdge[];
}

export interface TagCount {
	tag: string;
	direct_count: number;
	total_count: number;
	depth: number;
	is_explicit: boolean;
}

export interface TagRefactorFailure {
	path: string;
	reason:
		| "unsafe_frontmatter"
		| "tag_outside_editable_text"
		| "changed_since_preview"
		| "not_in_preview"
		| "io";
	detail: string | null;
}

export interface TagRefactorPlan {
	notes: { path: string; mtime_ms: number; inline_count: number; frontmatter_count: number }[];
	descendant_tags: string[];
	conflicts: string[];
	failures: TagRefactorFailure[];
}

export interface TagRefactorResult {
	changed_paths: string[];
	failures: TagRefactorFailure[];
	icon_error: string | null;
}

export interface PersonCount {
	handle: string;
	count: number;
}

export interface NoteTaskSummary {
	total_count: number;
	completed_count: number;
	open_count: number;
}

interface NoteTaskSummaryItem extends NoteTaskSummary {
	note_path: string;
}

export type TaskStatusKind = "todo" | "in_progress" | "done" | "cancelled";

export type TaskPriority = 0 | 1 | 2 | 3 | 4;

export type TaskView = "today" | "upcoming" | "all" | "done";

export type TaskFieldKey = "due" | "priority" | "completion" | "cancelled";

export interface TaskQueryFilters {
	note_paths: string[];
	folder_prefixes: string[];
	tags: string[];
	statuses: TaskStatusKind[];
	priorities: TaskPriority[];
	include_no_priority: boolean;
	due_before: string | null;
	due_after: string | null;
	due_none: boolean;
	include_done: boolean;
}

export interface TaskQueryRequest {
	space_path: string;
	view: TaskView;
	filters: TaskQueryFilters;
	today: string;
}

export interface TaskRecord {
	note_path: string;
	note_title: string;
	note_etag: string;
	note_updated_ms: number;
	start: number;
	indent: number;
	status: string;
	status_kind: TaskStatusKind;
	text: string;
	title: string;
	heading: string | null;
	due: string | null;
	priority: TaskPriority | null;
	completion: string | null;
	cancelled: string | null;
	tags: string[];
	invalid: TaskFieldKey[];
	parent_start: number | null;
	subtask_total: number;
	subtask_done: number;
}

export interface TaskFieldEdits {
	due?: string | null;
	priority?: TaskPriority | null;
	completion?: string | null;
	cancelled?: string | null;
}

export interface TaskEdit {
	note_path: string;
	etag: string;
	start: number;
	text: string;
	set_status?: string;
	set_fields?: TaskFieldEdits;
	set_title?: string;
	skip_subtasks?: boolean;
}

export interface TaskUpdateBatchRequest {
	space_path: string;
	today: string;
	edits: TaskEdit[];
}

export type TaskWriteOutcome =
	| { kind: "saved"; etag: string }
	| { kind: "index_failed"; etag: string }
	| { kind: "conflict" }
	| { kind: "failed"; message: string };

export interface TaskNoteWriteResult {
	note_path: string;
	outcome: TaskWriteOutcome;
}

export interface TaskCreateRequest {
	space_path: string;
	note_path: string;
	title: string;
	due: string | null;
	priority: TaskPriority | null;
	description: string | null;
}

export interface TaskCreateResult {
	note_path: string;
	start: number;
	outcome: TaskWriteOutcome;
}

export interface DirChildSummary {
	dir_rel_path: string;
	name: string;
	total_files_recursive: number;
	total_documents_recursive: number;
	truncated: boolean;
}

interface IndexRebuildResult {
	indexed: number;
	unreadable: string[];
}

export interface IndexProgress {
	completed: number;
	total: number;
}

interface AiContextAttachment {
	kind: "folder" | "file";
	path: string;
	label?: string | null;
}

interface AiContextIndexItem {
	path: string;
	label: string;
}

interface AiContextIndexResponse {
	folders: AiContextIndexItem[];
	files: AiContextIndexItem[];
}

interface AiContextManifestItem {
	kind: string;
	label: string;
	chars: number;
	est_tokens: number;
	truncated: boolean;
}

interface AiContextManifestResponse {
	items: AiContextManifestItem[];
	total_chars: number;
	est_tokens: number;
}

interface AiContextBuildResponse {
	payload: string;
	manifest: AiContextManifestResponse;
}

type GitSyncRepoMode = "managed_new_repo" | "adopted_existing_repo";
export type GitSyncConflictPolicy = "local_wins" | "remote_wins";
type GitSyncPhase =
	| "idle"
	| "detecting"
	| "setting_up"
	| "fetching"
	| "committing"
	| "pulling"
	| "pushing"
	| "success"
	| "error";
export type GitSyncRunMode = "manual" | "auto";
export type GitSyncErrorKind =
	| "store_read"
	| "sync_result_not_saved"
	| "sync_failed_and_result_not_saved";

export interface GitSyncInclusionSettings {
	include_templates: boolean;
	include_attachments: boolean;
	include_non_markdown_files: boolean;
}

export interface GitSyncConfig {
	enabled: boolean;
	remote_url: string;
	branch: string;
	repo_mode: GitSyncRepoMode;
	conflict_policy: GitSyncConflictPolicy;
	interval_minutes: number;
	inclusions: GitSyncInclusionSettings;
	last_success_at_ms: number | null;
	last_attempted_at_ms: number | null;
	last_error: string | null;
	consecutive_auto_sync_failures: number;
	paused: boolean;
	auto_sync_prompted: boolean;
	prompt_for_commit_message: boolean;
}

export interface GitSyncStatus {
	git_installed: boolean;
	configured: boolean;
	repo_detected: boolean;
	repo_root_matches_space: boolean;
	unsupported_parent_repo: boolean;
	repo_mode: GitSyncRepoMode | null;
	remote_url: string | null;
	branch: string | null;
	enabled: boolean;
	paused: boolean;
	auto_sync_prompted: boolean;
	prompt_for_commit_message: boolean;
	phase: GitSyncPhase;
	is_syncing: boolean;
	interval_minutes: number;
	conflict_policy: GitSyncConflictPolicy;
	inclusions: GitSyncInclusionSettings;
	last_success_at_ms: number | null;
	last_attempted_at_ms: number | null;
	last_error: string | null;
	error_kind: GitSyncErrorKind | null;
	consecutive_auto_sync_failures: number;
	detected_remote_url: string | null;
	detected_branch: string | null;
	local_change_count: number;
	ahead_count: number;
	behind_count: number;
	preflight_issue: string | null;
	conflict_risk: string | null;
	message: string | null;
}

export interface GitHistoryCommit {
	hash: string;
	rel_path: string;
	timestamp_ms: number;
	subject: string;
	added_count: number;
	modified_count: number;
	deleted_count: number;
}

export interface GitCommitDiff {
	commit: GitHistoryCommit;
	diff: string;
}

interface GitSyncContext {
	templates_folder?: string | null;
	attachment_storage_mode?: AttachmentStorageMode | null;
	attachment_folder?: string | null;
}

interface GitSyncRunRequest {
	mode: GitSyncRunMode;
	context: GitSyncContext;
	commit_message?: string | null;
}

interface GitSyncCommitMessagePromptRequest {
	title: string;
	description: string;
	placeholder: string;
	confirm_label: string;
	cancel_label: string;
}

interface GitSyncConfigPatch {
	enabled?: boolean;
	conflict_policy?: GitSyncConflictPolicy;
	interval_minutes?: number;
	inclusions?: GitSyncInclusionSettings;
	paused?: boolean;
	auto_sync_prompted?: boolean;
	prompt_for_commit_message?: boolean;
}

type LicenseMode = "community_build" | "licensed" | "trial_active" | "trial_expired";

export interface LicenseStatus {
	mode: LicenseMode;
	can_use_app: boolean;
	can_auto_update: boolean;
	is_official_build: boolean;
	purchase_url: string;
	support_url: string;
	trial_started_at_ms: number | null;
	trial_expires_at_ms: number | null;
	trial_remaining_seconds: number | null;
	activated_at_ms: number | null;
	license_key_masked: string | null;
	error_code: string | null;
}

export interface LicenseActivateResult {
	status: LicenseStatus;
}

export type AiProviderKind =
	| "openai"
	| "openai_compat"
	| "openrouter"
	| "anthropic"
	| "gemini"
	| "ollama"
	| "llama_cpp"
	| "codex_chatgpt"
	| "claude_code"
	| "cursor"
	| "grok"
	| "opencode"
	| "pi";

export type AiAssistantMode = "chat" | "create";

interface AiHeader {
	key: string;
	value: string;
}

export interface AiProfile {
	id: string;
	name: string;
	provider: AiProviderKind;
	model: string;
	chat_naming_model?: string | null;
	base_url: string | null;
	headers: AiHeader[];
	allow_private_hosts: boolean;
	reasoning_effort?: string | null;
}

export interface AiMessage {
	role: "system" | "user" | "assistant";
	content: string;
	context?: AiMessageContextItem[];
}

export interface AiMessageContextItem {
	kind: "file" | "folder" | "selection";
	label: string;
}

interface AiChatStartResult {
	job_id: string;
}

export interface AiModel {
	id: string;
	name: string;
	reasoning_effort?: AiReasoningEffortOption[] | null;
	default_reasoning_effort?: string | null;
}

interface AiReasoningEffortOption {
	effort: string;
	description?: string | null;
}

export interface AiChatHistorySummary {
	job_id: string;
	title: string;
	provider: AiProviderKind | null;
	created_at_ms: number;
	cancelled: boolean;
	model: string;
	preview: string;
}

export interface AiStoredToolEvent {
	tool: string;
	phase: "call" | "result" | "error";
	at_ms: number;
	call_id?: string | null;
	payload?: unknown;
	error?: string | null;
}

export interface AiChatHistoryDetail {
	messages: AiMessage[];
	tool_events: AiStoredToolEvent[];
}

type CommandDef<Args, Result> = { args: Args; result: Result };

export interface RolloverCandidate {
	id: string;
	source_path: string;
	source_date: string;
	original_date: string;
	text: string;
	nested_count: number;
	unfinished_nested_count: number;
	start: number;
	end: number;
	source_mtime_ms: number;
}

export interface RolloverMoveItem {
	id: string;
	source_path: string;
	start: number;
	end: number;
	source_mtime_ms: number;
}

export interface RolloverMoveResult {
	moved_count: number;
	destination_path: string;
	changed_paths: string[];
}

interface TauriCommands {
	app_info: CommandDef<void, AppInfo>;
	deeplink_open: CommandDef<{ url: string }, void>;
	deeplink_take_pending: CommandDef<void, import("./deeplink").PendingDeeplinks>;
	updater_check_release_channel: CommandDef<
		{ channel: "stable" | "alpha" },
		ReleaseChannelUpdate | null
	>;
	system_fonts_list: CommandDef<void, string[]>;
	system_monospace_fonts_list: CommandDef<void, string[]>;
	set_markdown_menu_visible: CommandDef<{ visible: boolean }, void>;
	set_period_note_menu_enabled: CommandDef<
		{ weekly: boolean; monthly: boolean; quarterly: boolean },
		void
	>;
	show_quick_note_window: CommandDef<void, void>;
	hide_quick_note_window: CommandDef<void, void>;
	show_quick_search_window: CommandDef<void, void>;
	hide_quick_search_window: CommandDef<void, void>;
	fit_quick_search_window: CommandDef<{ height: number }, void>;
	quick_search_open_in_main: CommandDef<{ target: QuickSearchTarget }, void>;
	reveal_main_window_after_startup: CommandDef<void, void>;
	read_clipboard_plain_text: CommandDef<void, string | null>;
	set_quick_note_global_shortcut: CommandDef<{ accelerator?: string | null }, void>;
	set_quick_search_global_shortcut: CommandDef<{ accelerator?: string | null }, void>;
	set_recent_spaces_menu: CommandDef<{ recent_spaces: string[] }, void>;
	set_menu_shortcuts: CommandDef<
		{
			accelerators: Record<string, string | null>;
		},
		void
	>;
	set_menu_labels: CommandDef<{ labels: Record<string, string> }, void>;
	app_set_icon: CommandDef<{ icon: AppSettings["ui"]["appIcon"] }, void>;
	diagnostics_sync_logging: CommandDef<void, boolean>;
	diagnostics_log_frontend: CommandDef<{ entries: FrontendLogEntry[] }, void>;
	diagnostics_clear_logs: CommandDef<void, void>;
	diagnostics_export_logs: CommandDef<{ dialog_title: string }, boolean>;
	menu_take_pending_commands: CommandDef<void, { command_id: string }[]>;
	set_window_vibrancy_theme: CommandDef<{ theme: string }, void>;
	open_external_markdown_path: CommandDef<{ path: string }, void>;
	external_markdown_window_path: CommandDef<void, string>;
	external_markdown_window_rel_path: CommandDef<void, string | null>;
	external_markdown_read: CommandDef<{ path: string }, ExternalMarkdownDoc>;
	external_markdown_write: CommandDef<
		{ path: string; text: string; base_mtime_ms: number },
		ExternalMarkdownWriteResult
	>;
	custom_theme_read: CommandDef<{ path: string }, string>;
	custom_theme_write: CommandDef<{ path: string; text: string }, void>;
	external_markdown_reveal: CommandDef<void, void>;
	external_markdown_finish_close: CommandDef<void, void>;
	document_print_current_window: CommandDef<void, void>;
	document_write_docx: CommandDef<
		{
			bytes: number[];
			dialog_title: string;
			expected_space_path: string;
			file_name: string;
			format_name: string;
		},
		boolean
	>;
	document_read_images_batch: CommandDef<
		{ expectedSpacePath: string; paths: string[] },
		Array<{ relPath: string; dataUrl: string | null }>
	>;
	license_bootstrap_status: CommandDef<void, LicenseStatus>;
	license_activate: CommandDef<{ license_key: string }, LicenseActivateResult>;
	license_clear_local: CommandDef<void, LicenseActivateResult>;
	space_create: CommandDef<{ path: string }, SpaceInfo>;
	space_create_named: CommandDef<{ name: string }, SpaceInfo>;
	space_open: CommandDef<{ path: string }, SpaceInfo>;
	space_get_current: CommandDef<void, string | null>;
	space_get_current_info: CommandDef<void, SpaceInfo | null>;
	space_close: CommandDef<void, void>;
	app_confirm_exit: CommandDef<void, void>;
	app_register_exit_listener: CommandDef<void, void>;
	app_report_exit_listener_failure: CommandDef<void, void>;
	space_list_dir: CommandDef<
		{
			dir?: string | null;
			recursive?: boolean | null;
			directories_only?: boolean | null;
			limit?: number | null;
		},
		FsEntry[]
	>;
	file_tree_appearance_list: CommandDef<void, Record<string, FileTreeAppearance>>;
	file_tree_appearance_set: CommandDef<
		{ path: string; color?: string | null; icon?: string | null },
		FileTreeAppearance | null
	>;
	file_tree_appearance_rename_path: CommandDef<{ from_path: string; to_path: string }, void>;
	file_tree_appearance_delete_path: CommandDef<{ path: string }, void>;
	list_collapse_state_get: CommandDef<{ path: string }, string[]>;
	list_collapse_state_set: CommandDef<{ path: string; branches: string[] }, void>;
	tag_appearance_list: CommandDef<void, Record<string, TagAppearance>>;
	tag_appearance_set: CommandDef<{ tag: string; icon?: string | null }, TagAppearance | null>;
	tag_refactor_plan: CommandDef<{ from: string; to: string | null }, TagRefactorPlan>;
	tag_refactor_apply: CommandDef<
		{
			from: string;
			to: string | null;
			notes: { path: string; mtime_ms: number }[];
			expected_space: string;
		},
		TagRefactorResult
	>;
	pinned_files_list: CommandDef<void, PinnedFiles>;
	pinned_files_toggle: CommandDef<{ path: string }, PinnedFiles>;
	pinned_files_rename_path: CommandDef<{ from_path: string; to_path: string }, PinnedFiles>;
	pinned_files_delete_path: CommandDef<{ path: string }, PinnedFiles>;
	space_list_markdown_files: CommandDef<
		{ dir?: string | null; recursive?: boolean | null; limit?: number | null },
		FsEntry[]
	>;
	space_list_non_markdown_files: CommandDef<
		{ dir?: string | null; limit?: number | null },
		FsEntryList
	>;
	space_dir_children_summary: CommandDef<{ dirs: string[] }, DirChildSummary[]>;
	space_read_text: CommandDef<{ path: string }, TextFileDoc>;
	daily_note_rollover_candidates: CommandDef<
		{ folder: string; before_date: string; source_date?: string | null },
		RolloverCandidate[]
	>;
	daily_note_rollover_move: CommandDef<
		{
			folder: string;
			destination_path: string;
			destination_date: string;
			destination_initial_text: string;
			items: RolloverMoveItem[];
		},
		RolloverMoveResult
	>;
	space_read_text_preview: CommandDef<
		{ path: string; max_bytes?: number | null },
		TextFilePreviewDoc
	>;
	space_read_text_previews_batch: CommandDef<
		{ paths: string[]; max_bytes?: number | null },
		TextFilePreviewDocBatch[]
	>;
	space_save_pasted_image: CommandDef<
		{
			source_path: string;
			target_dir: string;
			data_url: string;
			original_filename?: string | null;
		},
		SavedPastedImage
	>;
	space_import_images: CommandDef<
		{
			source_path: string;
			target_dir: string;
			file_paths: string[];
		},
		SavedPastedImage[]
	>;
	space_import_paths: CommandDef<
		{
			source_paths: string[];
			target_dir: string;
			conflict_policy?: ImportConflictPolicy | null;
		},
		SpaceImportResult
	>;
	space_read_pdf: CommandDef<{ path: string }, ArrayBuffer>;
	space_write_pdf: CommandDef<Uint8Array, TextFileWriteResult>;
	space_write_text: CommandDef<
		{ path: string; text: string; base_mtime_ms?: number | null },
		TextFileWriteResult
	>;
	space_link_unlinked_mentions: CommandDef<
		{ target_note_id: string; mentions: UnlinkedMention[] },
		LinkUnlinkedMentionsResult
	>;
	space_open_or_create_text: CommandDef<
		{ path: string; text: string; space_path?: string | null },
		OpenOrCreateTextResult
	>;
	space_create_dir: CommandDef<{ path: string }, void>;
	space_duplicate_path: CommandDef<{ path: string }, FsEntry>;
	space_rename_path: CommandDef<
		{ from_path: string; to_path: string; expected_space?: string },
		LinkRewriteResult
	>;
	space_delete_path: CommandDef<{ path: string; recursive?: boolean | null }, void>;
	space_resolve_abs_path: CommandDef<{ path: string }, string>;
	space_existing_files: CommandDef<{ paths: string[] }, string[]>;
	space_reveal_path: CommandDef<{ path: string }, void>;
	space_scan_attachments: CommandDef<void, AttachmentScan>;
	space_trash_unused_attachments: CommandDef<{ rel_paths: string[] }, AttachmentTrashResult>;
	space_relativize_path: CommandDef<{ abs_path: string }, string>;
	space_read_wiki_embeds_batch: CommandDef<
		{ targets: string[] },
		(
			| { kind: "ready"; target: string; path: string; text: string }
			| { kind: "missing"; target: string }
			| { kind: "error"; target: string; message: string }
		)[]
	>;
	space_missing_wikilinks_batch: CommandDef<{ targets: string[] }, string[]>;
	space_resolve_wikilink: CommandDef<{ target: string }, string | null>;
	space_resolve_image_wikilink: CommandDef<{ target: string }, string | null>;
	space_resolve_markdown_link: CommandDef<{ href: string; sourcePath: string }, string | null>;
	space_resolve_image_sources_batch: CommandDef<
		{
			expectedSpacePath: string;
			sourcePath: string;
			sources: Array<{ href: string; wikiEmbed: boolean }>;
		},
		Array<string | null>
	>;
	space_suggest_links: CommandDef<
		{
			request: {
				query: string;
				source_path?: string | null;
				markdown_only?: boolean | null;
				include_pdf?: boolean | null;
				include_images?: boolean | null;
				strip_markdown_ext?: boolean | null;
				relative_to_source?: boolean | null;
				limit?: number | null;
			};
		},
		{ path: string; title: string; insert_text: string }[]
	>;
	note_frontmatter_parse_properties: CommandDef<{ frontmatter?: string | null }, NoteProperty[]>;
	note_frontmatter_edit_property: CommandDef<
		{ frontmatter: string | null; edit: NotePropertyEdit },
		string | null
	>;
	databases_list: CommandDef<void, WorkspaceDatabaseSummary[]>;
	databases_get: CommandDef<{ database_id: string }, WorkspaceDatabaseDocument>;
	databases_create: CommandDef<
		{
			name: string;
			folder?: string | null;
			source?: DatabaseSource | null;
			pinned?: boolean | null;
			first_view: { name: string; layout: DatabaseConfig["view"]["layout"] };
		},
		WorkspaceDatabaseDocument
	>;
	databases_update: CommandDef<
		{ database: WorkspaceDatabaseDefinition },
		WorkspaceDatabaseDocument
	>;
	databases_set_pinned: CommandDef<
		{ database_id: string; pinned: boolean },
		WorkspaceDatabaseDocument
	>;
	databases_delete: CommandDef<{ database_id: string }, void>;
	databases_query_rows: CommandDef<
		{
			database_id: string;
			view_id: string;
			offset?: number | null;
			limit?: number | null;
		},
		WorkspaceDatabaseQueryResult
	>;
	databases_lane_values: CommandDef<
		{ database_id: string; view_id: string; column: DatabaseColumn },
		Record<string, number>
	>;
	databases_rename_lane: CommandDef<
		{
			request: {
				database_id: string;
				view_id: string;
				column: DatabaseColumn;
				from_values: string[];
				to_value: string;
				expected_space: string;
				expected_updated_at: string;
			};
		},
		NoteBatchResult
	>;
	databases_status_usage: CommandDef<{ status_ids: string[] }, StatusUsage[]>;
	databases_replace_statuses: CommandDef<
		{ replacements: Record<string, string>; paths: string[]; expected_space: string },
		StatusReplaceResult
	>;
	databases_restore_statuses: CommandDef<
		{ undo: StatusReplaceUndo; expected_space: string },
		StatusRestoreResult
	>;
	native_text_prompt: CommandDef<
		{
			request: {
				title: string;
				description: string;
				initial_value: string;
				confirm_label: string;
				cancel_label: string;
			};
		},
		string | null
	>;
	databases_update_cell: CommandDef<
		{
			note_path: string;
			column: DatabaseColumn;
			value: DatabaseCellValue;
			ignore_key_case?: boolean;
		},
		DatabaseRow
	>;
	databases_create_row: CommandDef<
		{
			database_id: string;
			initial_values?: DatabaseCreateRowInitialValue[] | null;
		},
		DatabaseCreateRowResult
	>;
	databases_preview_context: CommandDef<
		{ note_path: string; space_path?: string | null },
		WorkspaceDatabasePreviewContext
	>;
	databases_status_colors_get: CommandDef<void, Record<string, string>>;
	databases_status_color_set: CommandDef<
		{ status: string; color?: string | null },
		Record<string, string>
	>;
	index_rebuild: CommandDef<void, IndexRebuildResult>;
	index_sync: CommandDef<void, IndexRebuildResult>;
	search_advanced: CommandDef<{ request: SearchAdvancedRequest }, SearchResult[]>;
	search_parse_and_run: CommandDef<
		{ raw_query: string; limit?: number | null; include_archived?: boolean },
		SearchResult[]
	>;
	index_set_people_mentions_as_tags_enabled: CommandDef<{ enabled: boolean }, void>;
	archived_paths: CommandDef<void, ArchivedPathLists>;
	folder_set_archived: CommandDef<
		{ path: string; archived: boolean; expected_space: string },
		void
	>;
	notes_set_archived: CommandDef<
		{ paths: string[]; archived: boolean; expected_space: string },
		NoteBatchResult
	>;
	all_docs_list: CommandDef<
		{
			limit?: number | null;
			offset?: number | null;
			folder_prefix?: string | null;
			tag?: string | null;
			person?: string | null;
			sort_mode?: FileTreeSortMode | null;
			query?: string | null;
			pinned_paths?: string[] | null;
			paths?: string[] | null;
			archived?: boolean;
		},
		AllDocsItem[]
	>;
	all_docs_activity: CommandDef<
		{
			tag?: string | null;
			person?: string | null;
			excluded_folder_prefix?: string | null;
		},
		NoteActivityItem[]
	>;
	all_docs_count: CommandDef<
		{
			folder_prefix?: string | null;
			excluded_folder_prefix?: string | null;
			tag?: string;
			person?: string;
			archived?: boolean;
		},
		number
	>;
	index_calendar_activity: CommandDef<
		{
			from_date: string;
			to_date: string;
			daily_note_folder?: string | null;
		},
		CalendarDayActivity[]
	>;
	index_calendar_notes_for_date: CommandDef<
		{
			date: string;
			daily_note_folder?: string | null;
		},
		CalendarDateNote[]
	>;
	apple_calendar_access: CommandDef<void, AppleCalendarAccess>;
	apple_calendar_request_access: CommandDef<void, AppleCalendarAccess>;
	apple_calendar_list: CommandDef<void, AppleCalendar[]>;
	apple_calendar_events: CommandDef<{ request: AppleCalendarEventsRequest }, AppleCalendarEvent[]>;
	apple_calendar_event_notes: CommandDef<{ event_keys: string[] }, Partial<Record<string, string>>>;
	tags_list: CommandDef<
		{ limit?: number | null; offset?: number | null; query?: string | null },
		TagCount[]
	>;
	people_list: CommandDef<{ limit?: number | null; offset?: number | null }, PersonCount[]>;
	task_summaries_for_paths: CommandDef<{ note_paths: string[] }, NoteTaskSummaryItem[]>;
	tasks_query: CommandDef<{ request: TaskQueryRequest }, TaskRecord[]>;
	tasks_update_batch: CommandDef<{ request: TaskUpdateBatchRequest }, TaskNoteWriteResult[]>;
	tasks_create: CommandDef<{ request: TaskCreateRequest }, TaskCreateResult>;
	backlinks: CommandDef<{ note_id: string; space_path?: string | null }, BacklinkItem[]>;
	unlinked_mentions: CommandDef<{ note_id: string }, UnlinkedMentionsResult>;
	note_relationships: CommandDef<{ note_id: string }, NoteRelationship[]>;
	note_local_connections: CommandDef<{ note_id: string }, LocalNoteConnections>;
	space_connections: CommandDef<void, SpaceConnections>;
	git_sync_status_read: CommandDef<void, GitSyncStatus>;
	git_sync_config_read: CommandDef<void, GitSyncConfig | null>;
	git_sync_config_update: CommandDef<{ patch: GitSyncConfigPatch }, GitSyncConfig>;
	git_sync_run: CommandDef<{ request: GitSyncRunRequest }, GitSyncStatus>;
	git_sync_commit_message_prompt: CommandDef<
		{ request: GitSyncCommitMessagePromptRequest },
		string | null
	>;
	git_history_list: CommandDef<{ path: string; limit?: number | null }, GitHistoryCommit[]>;
	git_history_diff: CommandDef<{ path: string; commit: GitHistoryCommit }, GitCommitDiff>;
	git_history_note_text: CommandDef<{ path: string; commit: GitHistoryCommit }, string>;

	ai_profiles_list: CommandDef<void, AiProfile[]>;
	ai_active_profile_get: CommandDef<void, string | null>;
	ai_active_profile_set: CommandDef<{ id: string | null }, void>;
	ai_profile_upsert: CommandDef<{ profile: AiProfile }, AiProfile>;
	ai_secret_set: CommandDef<{ profile_id: string; api_key: string }, void>;
	ai_secret_clear: CommandDef<{ profile_id: string }, void>;
	ai_secret_status: CommandDef<{ profile_id: string }, boolean>;
	ai_chat_start: CommandDef<
		{
			request: {
				profile_id: string;
				messages: AiMessage[];
				thread_id?: string;
				mode: AiAssistantMode;
				context?: string;
				context_manifest?: unknown;
				audit?: boolean;
			};
		},
		AiChatStartResult
	>;
	ai_chat_cancel: CommandDef<{ job_id: string }, void>;
	ai_models_list: CommandDef<{ profile_id: string; provider?: AiProviderKind | null }, AiModel[]>;
	ai_chat_history_list: CommandDef<{ limit?: number | null }, AiChatHistorySummary[]>;
	ai_chat_history_get: CommandDef<{ job_id: string }, AiChatHistoryDetail>;
	ai_context_index: CommandDef<void, AiContextIndexResponse>;
	ai_context_build: CommandDef<
		{
			request: {
				attachments: AiContextAttachment[];
				char_budget?: number | null;
			};
		},
		AiContextBuildResponse
	>;
}

export class TauriInvokeError extends Error {
	raw: unknown;

	constructor(message: string, raw: unknown) {
		super(message);
		this.name = "TauriInvokeError";
		this.raw = raw;
	}
}

function errorMessage(raw: unknown): string {
	if (raw instanceof Error) return raw.message;
	if (typeof raw === "string") return raw;
	if (raw && typeof raw === "object") {
		const obj = raw as { message?: unknown; error?: unknown };
		const maybeMessage = obj.message;
		if (typeof maybeMessage === "string") return maybeMessage;
		const maybeError = obj.error;
		if (typeof maybeError === "string") return maybeError;
	}
	return "Unknown error";
}

export async function writeSpacePdf(
	path: string,
	bytes: Uint8Array,
	baseEtag: string,
): Promise<TauriCommands["space_write_pdf"]["result"]> {
	try {
		return await tauriInvoke("space_write_pdf" satisfies keyof TauriCommands, bytes, {
			headers: { "x-glyph-path": encodeURIComponent(path), "x-glyph-base-etag": baseEtag },
		});
	} catch (raw) {
		throw new TauriInvokeError(errorMessage(raw), raw);
	}
}

function asInvokePayload(value: unknown): Record<string, unknown> {
	if (value == null) return {};
	if (typeof value !== "object" || Array.isArray(value)) return {};
	return value as Record<string, unknown>;
}

type ArgsTuple<K extends keyof TauriCommands> = TauriCommands[K]["args"] extends void
	? []
	: [TauriCommands[K]["args"]];

export function spaceAssetUrl(relPath: string): string {
	const encoded = relPath
		.replace(/\\/g, "/")
		.replace(/^\/+/, "")
		.split("/")
		.filter((segment) => segment.length > 0)
		.map((segment) => encodeURIComponent(segment))
		.join("/");
	return `glyphasset://localhost/${encoded}`;
}

const STARTUP_UNTRACKED_COMMANDS: ReadonlySet<keyof TauriCommands> = new Set([
	"index_sync",
	"index_rebuild",
	"updater_check_release_channel",
]);

export async function invoke<K extends keyof TauriCommands>(
	command: K,
	...args: ArgsTuple<K>
): Promise<TauriCommands[K]["result"]> {
	try {
		const payload = args.length > 0 ? asInvokePayload(args[0]) : {};
		const pending = tauriInvoke(command, payload);
		return (await (STARTUP_UNTRACKED_COMMANDS.has(command)
			? pending
			: holdStartupReveal(pending))) as TauriCommands[K]["result"];
	} catch (raw) {
		throw new TauriInvokeError(errorMessage(raw), raw);
	}
}
