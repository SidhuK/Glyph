import { AnimatePresence, m, useReducedMotion } from "motion/react";
import { useCallback, useState } from "react";
import { cn } from "@/lib/utils";

const MORPH_DURATION_S = 0.42;
const MORPH_EASE = [0.19, 1, 0.22, 1] as const;
const MORPH_TRANSITION = { duration: MORPH_DURATION_S, ease: MORPH_EASE };

interface MorphTextProps {
	text: string;
	sourceKey: string;
	morphFromKey?: string | null;
	mountFromText?: string | null;
	className?: string;
}

interface MorphState {
	id: number;
	phase: "from" | "to";
	fromText: string;
}

let nextMorphId = 0;

function charKeys(text: string): Array<{ char: string; key: string }> {
	const seen = new Map<string, number>();
	return Array.from(text, (char) => {
		const occurrence = (seen.get(char) ?? 0) + 1;
		seen.set(char, occurrence);
		return { char, key: `${char}\u0000${String(occurrence)}` };
	});
}

export function MorphText({
	text,
	sourceKey,
	morphFromKey,
	mountFromText,
	className,
}: MorphTextProps) {
	const reduceMotion = useReducedMotion();
	const [previous, setPrevious] = useState({ text, sourceKey });
	const [morph, setMorph] = useState<MorphState | null>(() =>
		mountFromText && mountFromText !== text && !reduceMotion
			? { id: nextMorphId++, phase: "from", fromText: mountFromText }
			: null,
	);
	const [fadeId, setFadeId] = useState<number | null>(null);

	if (previous.text !== text || previous.sourceKey !== sourceKey) {
		setPrevious({ text, sourceKey });
		const isRename = text !== previous.text && morphFromKey === previous.sourceKey;
		if (!isRename) {
			setMorph(null);
			setFadeId(null);
		} else if (reduceMotion) {
			setFadeId(nextMorphId++);
		} else {
			setMorph({
				id: nextMorphId++,
				phase: morph ? "to" : "from",
				fromText: previous.text,
			});
		}
	}

	const morphRef = useCallback(
		(node: HTMLSpanElement | null) => {
			if (!node || !morph) return;
			if (morph.phase === "from") setMorph({ ...morph, phase: "to" });
		},
		[morph],
	);
	const settle = () => {
		const settledId = morph?.phase === "to" ? morph.id : null;
		setMorph((current) => (current && current.id === settledId ? null : current));
	};

	if (!morph) {
		return (
			<span key={fadeId ?? "rest"} className={cn(className, fadeId !== null && "morphTextFade")}>
				{text}
			</span>
		);
	}

	const shownText = morph.phase === "from" ? morph.fromText : text;
	return (
		<span className={cn(className, "morphText")}>
			<span className="sr-only">{text}</span>
			<span ref={morphRef} className="morphTextChars" aria-hidden="true">
				<AnimatePresence mode="popLayout" initial={false} onExitComplete={settle}>
					{charKeys(shownText).map(({ char, key }) => (
						<m.span
							key={key}
							layout="position"
							className="morphTextChar"
							initial={{ opacity: 0, filter: "blur(2px)" }}
							animate={{ opacity: 1, filter: "blur(0px)", y: 0 }}
							exit={{ opacity: 0, filter: "blur(2px)", y: 2 }}
							transition={MORPH_TRANSITION}
							onAnimationComplete={settle}
							onLayoutAnimationComplete={settle}
						>
							{char}
						</m.span>
					))}
				</AnimatePresence>
			</span>
		</span>
	);
}
