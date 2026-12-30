const TONE_STRENGTHS = [32, 50, 68, 82, 92, 100];

const MOODS = [
	{
		shade: "--text-primary",
		glow: "--interactive-accent",
		glowByTone: [45, 45, 40, 30, 16, 0],
	},
	{
		shade: "--palette-purple",
		glow: "--palette-orange",
		glowByTone: [0, 25, 50, 75, 90, 100],
	},
	{
		shade: "--palette-blue",
		glow: "--palette-cyan",
		glowByTone: [0, 10, 25, 45, 70, 90],
	},
];

export function resolveFolderInks(canvas: HTMLCanvasElement): string[][] {
	const computed = getComputedStyle(canvas);
	return MOODS.map(({ shade, glow, glowByTone }) =>
		glowByTone.map((glowShare, index) => {
			const ink = `color-mix(in srgb, var(${glow}) ${glowShare}%, var(${shade}))`;
			canvas.style.color = `color-mix(in srgb, ${ink} ${TONE_STRENGTHS[index]}%, var(--bg-canvas))`;
			return computed.color;
		}),
	);
}
