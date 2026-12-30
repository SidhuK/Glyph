import { CROUCH_MS, type Hop, RESTING_FRAME, frameAt, landingTime } from "./hopFrame";
import type { PaperId } from "./papers";

const HOVER_INTENT_MS = 90;
const SETTLE_MS = 880;
const MIN_PAPER_STAY_MS = 200;
const REHOP_AFTER_MS = 300;
const HOVER_TOUR: readonly PaperId[] = ["page", "sticky", "todo", "asterisk", "page"];

export class NewNoteHopPlayer {
	private frame = RESTING_FRAME;
	private hop: Hop | null = null;
	private startedAtMs = 0;
	private animationRequest = 0;
	private intentTimer = 0;
	private attended = false;
	private still = false;
	private upcomingPapers: PaperId[] = [];
	private tiltDirection = 1;
	private notify = () => {};

	readonly subscribe = (listener: () => void) => {
		this.notify = listener;
		return () => {
			window.clearTimeout(this.intentTimer);
			window.cancelAnimationFrame(this.animationRequest);
			this.animationRequest = 0;
		};
	};

	readonly getFrame = () => this.frame;

	attend(still: boolean) {
		this.still = still;
		if (this.attended) return;
		this.attended = true;
		if (this.hop) return;
		this.intentTimer = window.setTimeout(() => this.startTour(), HOVER_INTENT_MS);
	}

	leave() {
		this.attended = false;
		window.clearTimeout(this.intentTimer);
		if (!this.hop?.to) return;
		if (!this.hop.from && this.sinceLandingMs(this.hop) < 0) {
			const cancelledAtMs = performance.now() - this.startedAtMs;
			this.hop = { ...this.hop, to: null, cancelledAtMs };
		}
		this.requestTick();
	}

	press(still: boolean) {
		this.still = still;
		window.clearTimeout(this.intentTimer);
		this.upcomingPapers = [];
		const landed = this.hop && this.sinceLandingMs(this.hop) >= 0;
		const shownPaper = (landed ? this.hop?.to : this.hop?.from) ?? null;
		this.start(shownPaper, "page", performance.now() - CROUCH_MS);
	}

	private startTour() {
		this.upcomingPapers = this.still ? ["page"] : [...HOVER_TOUR];
		this.continueTour(null);
	}

	private continueTour(from: PaperId | null) {
		const nextPaper = this.upcomingPapers.shift();
		if (nextPaper) this.start(from, nextPaper);
	}

	private start(from: PaperId | null, to: PaperId | null, startedAtMs = performance.now()) {
		this.tiltDirection = -this.tiltDirection;
		this.hop = {
			from,
			to,
			tiltDirection: this.tiltDirection,
			still: this.still,
			cancelledAtMs: null,
		};
		this.startedAtMs = startedAtMs;
		this.requestTick();
	}

	private sinceLandingMs(hop: Hop) {
		return performance.now() - this.startedAtMs - landingTime(hop);
	}

	private readonly tick = () => {
		this.animationRequest = 0;
		if (!this.hop) return;
		const sinceLandingMs = this.sinceLandingMs(this.hop);
		if (this.hop.to && !this.attended && sinceLandingMs >= MIN_PAPER_STAY_MS) {
			this.start(this.hop.to, null);
		} else if (!this.hop.to && this.attended && sinceLandingMs >= REHOP_AFTER_MS) {
			this.startTour();
		} else if (this.hop.to && sinceLandingMs >= SETTLE_MS) {
			this.continueTour(this.hop.to);
		}
		this.frame = frameAt(this.hop, performance.now() - this.startedAtMs);
		this.notify();
		if (this.sinceLandingMs(this.hop) < SETTLE_MS) this.requestTick();
		else if (!this.hop.to) this.hop = null;
	};

	private requestTick() {
		this.animationRequest ||= window.requestAnimationFrame(this.tick);
	}
}
