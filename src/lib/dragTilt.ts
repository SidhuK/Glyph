import type { DragMoveEvent } from "@dnd-kit/react";
import { prefersReducedMotion } from "./motionPreferences";

const MAX_TILT_DEG = 3;
const TILT_PER_PX_PER_MS = 4;
const VELOCITY_SAMPLE_SCALE = 100;
const TILT_SETTLE_MS = 360;
const TILT_ANIMATION_ID = "drag-tilt";

export function tiltDraggedCard(event: DragMoveEvent) {
	const element = event.operation.source?.element;
	if (!element || prefersReducedMotion()) return;
	const pxPerMs = event.operation.position.velocity.x / VELOCITY_SAMPLE_SCALE;
	const tilt = Math.max(-MAX_TILT_DEG, Math.min(MAX_TILT_DEG, pxPerMs * TILT_PER_PX_PER_MS));
	for (const animation of element.getAnimations()) {
		if (animation.id === TILT_ANIMATION_ID) animation.cancel();
	}
	const animation = element.animate([{ rotate: `${tilt}deg` }, { rotate: "0deg" }], {
		duration: TILT_SETTLE_MS,
		easing: "ease-out",
	});
	animation.id = TILT_ANIMATION_ID;
}
