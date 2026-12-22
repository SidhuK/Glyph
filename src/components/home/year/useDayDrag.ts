import { type PointerEvent, useState } from "react";
import { type DaySpan, spanBetween } from "./daySpan";

export function dayCellOf(target: EventTarget | null): HTMLElement | null {
	return target instanceof HTMLElement && target.dataset.date ? target : null;
}

function dayUnderPointer(event: PointerEvent<HTMLElement>): string | undefined {
	const cell = dayCellOf(document.elementFromPoint(event.clientX, event.clientY));
	return event.currentTarget.contains(cell) ? cell?.dataset.date : undefined;
}

export function useDayDrag(
	onDraft: (span: DaySpan | null) => void,
	onChoose: (span: DaySpan) => void,
) {
	const [drag, setDrag] = useState<{ from: string; to: string } | null>(null);
	const end = () => {
		setDrag(null);
		onDraft(null);
	};
	return {
		isDragging: drag !== null && drag.from !== drag.to,
		dragHandlers: {
			onPointerDown: (event: PointerEvent<HTMLElement>) => {
				const dateKey = dayCellOf(event.target)?.dataset.date;
				if (event.button !== 0 || !dateKey) return;
				event.currentTarget.setPointerCapture(event.pointerId);
				setDrag({ from: dateKey, to: dateKey });
			},
			onPointerMove: (event: PointerEvent<HTMLElement>) => {
				if (!drag) return;
				const to = dayUnderPointer(event);
				if (!to || to === drag.to) return;
				setDrag({ from: drag.from, to });
				onDraft(spanBetween(drag.from, to));
			},
			onPointerUp: (event: PointerEvent<HTMLElement>) => {
				if (!drag) return;
				onChoose(spanBetween(drag.from, dayUnderPointer(event) ?? drag.to));
				end();
			},
			onPointerCancel: end,
		},
	};
}
