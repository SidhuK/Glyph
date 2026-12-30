import { format } from "date-fns";
import { uniqueSiblingFileName } from "../hooks/fileTreeHelpers";
import { i18n } from "../i18n";
import { joinRelPath } from "../utils/path";
import { isMissingFileError } from "./fsErrors";
import { splitNoteSource } from "./noteSource";
import type { AppleCalendarSettings } from "./settings/appleCalendar";
import { type AppleCalendarEvent, type FsEntry, invoke } from "./tauri";
import { renderTemplate } from "./templates";

const MAX_NOTE_NAME_LENGTH = 70;
const EVENT_PROPERTY_RE = /^event:.*\r?\n/m;
const EVENT_VARIABLE_VALUE_RE = /(:[ \t]+)(\{\{\s*(?:title|event_\w+)\s*\}\})[ \t]*$/gim;

interface CreateMeetingNoteOptions {
	event: AppleCalendarEvent;
	spacePath: string;
	settings: Pick<AppleCalendarSettings, "notesFolder" | "notesTemplate">;
}

export function eventTitle(event: AppleCalendarEvent): string {
	return event.title.trim() || i18n.t("shell:calendar.events.untitled");
}

function meetingNoteName(title: string): string {
	const name = title
		.replace(/\s*[:/\\|]\s+/g, " - ")
		.replace(/[:/\\|]/g, "-")
		.replace(/[<>"?*#^[\]\p{Cc}]/gu, " ")
		.replace(/\s+/g, " ")
		.replace(/^[\s.-]+/, "");
	return (
		Array.from(name)
			.slice(0, MAX_NOTE_NAME_LENGTH)
			.join("")
			.replace(/[\s.-]+$/, "") || i18n.t("shell:calendar.events.untitled")
	);
}

function meetingNoteFileName(event: AppleCalendarEvent, siblings: FsEntry[]): string {
	const name = meetingNoteName(eventTitle(event));
	const fileName = uniqueSiblingFileName(siblings, name, "md");
	if (!event.is_repeating && fileName === `${name}.md`) return fileName;
	return uniqueSiblingFileName(siblings, `${name} ${eventDate(event)}`, "md");
}

function eventDate(event: AppleCalendarEvent): string {
	return format(event.start_ms, "yyyy-MM-dd");
}

function eventTimeRange(event: AppleCalendarEvent): string {
	if (event.is_all_day) return "";
	return `${format(event.start_ms, "HH:mm")} – ${format(event.end_ms, "HH:mm")}`;
}

function meetingFrontmatter(event: AppleCalendarEvent): string {
	const time = eventTimeRange(event);
	const lines = [
		`date: ${eventDate(event)}`,
		time && `time: ${JSON.stringify(time)}`,
		event.calendar_title && `calendar: ${JSON.stringify(event.calendar_title)}`,
		event.attendees.length > 0 && "attendees:",
		...event.attendees.map((name) => `  - ${JSON.stringify(name)}`),
		event.location && `location: ${JSON.stringify(event.location)}`,
		`event: ${JSON.stringify(event.key)}`,
	];
	return `---\n${lines.filter(Boolean).join("\n")}\n---\n`;
}

async function linkedToEvent(markdown: string, event: AppleCalendarEvent): Promise<string> {
	const source = markdown.endsWith("\n") ? markdown : `${markdown}\n`;
	const { frontmatter, body } = splitNoteSource(source);
	if (frontmatter === null) return `${meetingFrontmatter(event)}\n${body}`;
	const linked = frontmatter
		.replace(EVENT_PROPERTY_RE, "")
		.replace(
			/---(\s*)$/,
			(fence, lineBreak: string) => `event: ${JSON.stringify(event.key)}${lineBreak}${fence}`,
		);
	await invoke("note_frontmatter_parse_properties", { frontmatter: linked });
	return linked + body;
}

function defaultBody(event: AppleCalendarEvent): string {
	const notes = i18n.t("shell:calendar.events.noteHeadings.notes");
	const actionItems = i18n.t("shell:calendar.events.noteHeadings.actionItems");
	return `# ${eventTitle(event)}\n\n## ${notes}\n\n## ${actionItems}\n\n- [ ] \n`;
}

async function meetingNoteBody(
	{ event, spacePath, settings }: CreateMeetingNoteOptions,
	destinationPath: string,
): Promise<string> {
	if (!settings.notesTemplate) return defaultBody(event);
	const template = await invoke("space_read_text", { path: settings.notesTemplate });
	const context = {
		destinationPath,
		spaceRootPath: spacePath,
		date: new Date(event.start_ms),
		variables: {
			title: eventTitle(event),
			event_time: eventTimeRange(event),
			event_attendees: event.attendees.join(", "),
			event_location: event.location ?? "",
			event_calendar: event.calendar_title,
			event_url: event.url ?? "",
			event_notes: event.invite_text ?? "",
		},
	};
	const { frontmatter, body } = splitNoteSource(template.text);
	const properties = (frontmatter ?? "").replace(
		EVENT_VARIABLE_VALUE_RE,
		(_, prefix: string, variable: string) =>
			prefix + JSON.stringify(renderTemplate(variable, context)),
	);
	return renderTemplate(properties, context) + renderTemplate(body, context);
}

export async function openOrCreateMeetingNote(options: CreateMeetingNoteOptions): Promise<string> {
	const { event, settings, spacePath } = options;
	const linkedNotes = await invoke("apple_calendar_event_notes", { event_keys: [event.key] });
	const linkedNote = linkedNotes[event.key];
	if (linkedNote) return linkedNote;

	const siblings = await invoke("space_list_dir", {
		dir: settings.notesFolder,
		recursive: false,
	}).catch((error: unknown): FsEntry[] => {
		if (isMissingFileError(error)) return [];
		throw error;
	});
	const path = joinRelPath(settings.notesFolder, meetingNoteFileName(event, siblings));
	const body = await meetingNoteBody(options, path);
	await invoke("space_open_or_create_text", {
		path,
		text: await linkedToEvent(body, event),
		space_path: spacePath,
	});
	return path;
}
