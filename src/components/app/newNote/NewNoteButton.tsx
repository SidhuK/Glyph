import { useReducedMotion } from "motion/react";
import { useState, useSyncExternalStore } from "react";
import { NewNoteHopPlayer } from "./NewNoteHopPlayer";
import { NewNoteIcon } from "./NewNoteIcon";

interface NewNoteButtonProps {
	label: string;
	title: string;
	shortcutLabel: string;
	onNewNote: () => void;
}

export function NewNoteButton({ label, title, shortcutLabel, onNewNote }: NewNoteButtonProps) {
	const still = useReducedMotion() ?? false;
	const [player] = useState(() => new NewNoteHopPlayer());
	const frame = useSyncExternalStore(player.subscribe, player.getFrame);
	return (
		<button
			type="button"
			className="sidebarQuickActionBtn sidebarNavBtn sidebarNewNoteBtn"
			data-kind="new-note"
			aria-label={label}
			title={shortcutLabel ? `${title} (${shortcutLabel})` : title}
			onPointerEnter={() => player.attend(still)}
			onPointerLeave={() => player.leave()}
			onFocus={(event) => {
				if (event.currentTarget.matches(":focus-visible")) player.attend(still);
			}}
			onBlur={() => player.leave()}
			onClick={() => {
				player.press(still);
				onNewNote();
			}}
		>
			<span
				className="newNoteGlow"
				aria-hidden="true"
				style={{ color: frame.color, opacity: frame.glowOpacity }}
			/>
			<NewNoteIcon frame={frame} />
			<span className="sidebarQuickActionLabel">{label}</span>
			{shortcutLabel ? <span className="sidebarQuickActionShortcut">{shortcutLabel}</span> : null}
		</button>
	);
}
