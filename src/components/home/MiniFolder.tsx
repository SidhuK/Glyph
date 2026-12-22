import type { EditorTextColor } from "../editor/textColors";

export function MiniFolder({ color }: { color: EditorTextColor | null }) {
	return (
		<svg
			className="miniFolder"
			data-color={color ?? "none"}
			width="13"
			height="10"
			viewBox="0 0 13 10"
			aria-hidden="true"
		>
			<path d="M0 4C0 2.4.6 1.8 2 1.8h2.2C5.8 1.8 5.7 0 7.6 0H11c1.4 0 2 .6 2 2v6c0 1.4-.6 2-2 2H2C.6 10 0 9.4 0 8Z" />
		</svg>
	);
}
