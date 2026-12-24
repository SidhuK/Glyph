export const SAMPLE_NOTE_COUNT = 117;

type SampleTone = "green" | "orange" | "purple" | "blue";
export type SampleTag = "walks" | "kitchen" | "home" | "ideas";

export const TAG_TONES = {
	walks: "green",
	kitchen: "orange",
	home: "purple",
	ideas: "blue",
} as const satisfies Record<SampleTag, SampleTone>;

interface SampleNote {
	readonly id: string;
	readonly tag?: SampleTag;
}

export const SAMPLE_NOTES: readonly SampleNote[] = [
	{ id: "walk", tag: "walks" },
	{ id: "bread", tag: "kitchen" },
	{ id: "reading" },
	{ id: "garden", tag: "home" },
	{ id: "questions" },
	{ id: "light", tag: "ideas" },
	{ id: "winter" },
	{ id: "letters" },
];

interface SampleFolder {
	readonly id: string;
	readonly tone?: SampleTone;
}

export const SAMPLE_FOLDERS: readonly SampleFolder[] = [
	{ id: "garden", tone: "green" },
	{ id: "home", tone: "purple" },
	{ id: "journal" },
	{ id: "projects", tone: "orange" },
	{ id: "walks", tone: "blue" },
];
