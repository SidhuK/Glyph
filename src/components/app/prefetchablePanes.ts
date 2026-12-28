import { holdStartupReveal } from "../../lib/startupReveal";

export const loadMarkdownEditorPane = () =>
	holdStartupReveal(
		import("../preview/MarkdownEditorPane").then((module) => ({
			default: module.MarkdownEditorPane,
		})),
	);

export const loadDatabasesPane = () =>
	holdStartupReveal(
		import("../databases/DatabasesPane").then((module) => ({
			default: module.DatabasesPane,
		})),
	);

export const loadActivityTimelinePane = () =>
	holdStartupReveal(
		import("./ActivityTimelinePane").then((module) => ({
			default: module.ActivityTimelinePane,
		})),
	);

export const loadArchivePane = () =>
	holdStartupReveal(
		import("./ArchivePane").then((module) => ({
			default: module.ArchivePane,
		})),
	);

export const loadNotesHome = () =>
	holdStartupReveal(
		import("../home/NotesHome").then((module) => ({
			default: module.NotesHome,
		})),
	);

export const loadTasksPane = () =>
	holdStartupReveal(
		import("../tasks/TasksPane").then((module) => ({
			default: module.TasksPane,
		})),
	);
