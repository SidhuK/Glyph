import { useCallback, useEffect, useRef, useState } from "react";

export type EditorSavePulse = "saved" | "reloaded";

const EDITOR_SAVE_PULSE_MS = 1400;

export function useEditorSaveIndicator() {
	const [saving, setSaving] = useState(false);
	const [loading, setLoading] = useState(false);
	const [pulse, setPulse] = useState<EditorSavePulse | null>(null);
	const pulseTimerRef = useRef<number | null>(null);

	const clearPulseTimer = useCallback(() => {
		if (pulseTimerRef.current !== null) {
			window.clearTimeout(pulseTimerRef.current);
			pulseTimerRef.current = null;
		}
	}, []);

	const flashPulse = useCallback(
		(next: EditorSavePulse) => {
			clearPulseTimer();
			setPulse(next);
			pulseTimerRef.current = window.setTimeout(() => {
				pulseTimerRef.current = null;
				setPulse((current) => (current === next ? null : current));
			}, EDITOR_SAVE_PULSE_MS);
		},
		[clearPulseTimer],
	);

	const clearPulse = useCallback(() => {
		clearPulseTimer();
		setPulse(null);
	}, [clearPulseTimer]);

	useEffect(() => () => clearPulseTimer(), [clearPulseTimer]);

	const resolveLabel = useCallback(
		(isDirty: boolean): string | null => {
			if (loading) return "Opening";
			if (saving) return "Saving";
			if (isDirty) return "Edited";
			if (pulse === "reloaded") return "Fresh";
			if (pulse === "saved") return "Saved";
			return null;
		},
		[loading, pulse, saving],
	);

	const resolveState = useCallback(
		(isDirty: boolean): "loading" | "saving" | "edited" | "saved" | undefined => {
			if (loading) return "loading";
			if (saving) return "saving";
			if (isDirty) return "edited";
			if (pulse === "saved") return "saved";
			return undefined;
		},
		[loading, pulse, saving],
	);

	return { setSaving, setLoading, flashPulse, clearPulse, resolveLabel, resolveState };
}
