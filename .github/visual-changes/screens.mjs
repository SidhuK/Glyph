export const THEMES = ["light", "dark"];

export const SCREENS = [
	{
		name: "editor",
		open: async () => {},
		ready: { selector: ".ProseMirror", text: "Launch checklist" },
	},
	{
		name: "notes",
		open: (app) => app.click('[data-sidebar-key="allNotes"]'),
		ready: { selector: "main", text: "Interview notes" },
	},
	{
		name: "tasks",
		open: (app) => app.click('[data-sidebar-key="tasks"]'),
		ready: { selector: ".tasksPane", text: "Send the press kit" },
	},
	{
		name: "collections",
		open: (app) => app.click('[data-sidebar-key="databases"]'),
		ready: { selector: ".databaseHostPane", text: "Website refresh" },
	},
	{
		name: "settings",
		open: async (app) => {
			await app.runCommand("open-settings");
			await app.click('[data-tab="appearance"]');
		},
		ready: { selector: '[data-settings-search-id="appearance-theme-mode"]' },
		hide: "#root",
	},
];
