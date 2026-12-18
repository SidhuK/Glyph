import { cssEasing, prefersReducedMotion } from "./motionPreferences";

const FLIGHT_WINDOW_MS = 1500;

type FlightChannel = "datePick" | "iconPick";

interface PendingFlight {
	rect: DOMRect;
	at: number;
}

const pending = new Map<FlightChannel, PendingFlight>();

export function recordFlight(channel: FlightChannel, source: Element | null) {
	if (!source || prefersReducedMotion()) return;
	pending.set(channel, { rect: source.getBoundingClientRect(), at: performance.now() });
}

export function landFlight(
	channel: FlightChannel,
	node: HTMLElement | null,
	options: { duration: number; easing: string; scaleFrom?: boolean },
) {
	if (!node) return;
	const flight = pending.get(channel);
	if (!flight || performance.now() - flight.at > FLIGHT_WINDOW_MS) return;
	pending.delete(channel);
	const to = node.getBoundingClientRect();
	if (to.width === 0) return;
	const dx = flight.rect.left + flight.rect.width / 2 - (to.left + to.width / 2);
	const dy = flight.rect.top + flight.rect.height / 2 - (to.top + to.height / 2);
	const scale = options.scaleFrom ? flight.rect.width / to.width : 1;
	node.animate(
		[{ transform: `translate(${dx}px, ${dy}px) scale(${scale})` }, { transform: "none" }],
		{ duration: options.duration, easing: options.easing },
	);
}

export function landDatePick(node: HTMLElement | null) {
	landFlight("datePick", node, { duration: 250, easing: cssEasing("--ease-out-quint") });
}

export function landIconPick(node: HTMLElement | null) {
	landFlight("iconPick", node, {
		duration: 300,
		easing: cssEasing("--ease-spring-snappy"),
		scaleFrom: true,
	});
}
