const IDLE_TURNS_BEFORE_SETTLED = 8;

let settledCallbacks: (() => void)[] = [];
let tracking = false;
let pendingWork = 0;
let idleGeneration = 0;
let windowRevealed = false;
const windowRevealListeners = new Set<() => void>();

function nextEventLoopTurn(): Promise<void> {
	return new Promise((resolve) => {
		const channel = new MessageChannel();
		channel.port1.onmessage = () => {
			channel.port1.close();
			resolve();
		};
		channel.port2.postMessage(null);
	});
}

async function settleOnceIdle() {
	const generation = ++idleGeneration;
	for (let turn = 0; turn < IDLE_TURNS_BEFORE_SETTLED; turn += 1) {
		await nextEventLoopTurn();
		if (pendingWork > 0 || generation !== idleGeneration) return;
	}
	const callbacks = settledCallbacks;
	if (callbacks.length === 0) return;
	tracking = false;
	settledCallbacks = [];
	for (const callback of callbacks) callback();
}

export function trackStartupWork() {
	tracking = true;
}

export function holdStartupReveal<T>(work: Promise<T>): Promise<T> {
	if (!tracking) return work;
	pendingWork += 1;
	const release = () => {
		pendingWork -= 1;
		if (pendingWork === 0 && settledCallbacks.length > 0) void settleOnceIdle();
	};
	void work.then(release, release);
	return work;
}

export function whenStartupSettles(callback: () => void) {
	settledCallbacks.push(callback);
	if (pendingWork === 0) void settleOnceIdle();
}

export function startupSettledWithin(deadlineMs: number): Promise<true> {
	trackStartupWork();
	return new Promise((resolve) => {
		const deadline = setTimeout(() => resolve(true), deadlineMs);
		whenStartupSettles(() => {
			clearTimeout(deadline);
			resolve(true);
		});
	});
}

export function markWindowRevealed() {
	if (windowRevealed) return;
	windowRevealed = true;
	for (const listener of windowRevealListeners) listener();
}

export function isWindowRevealed(): boolean {
	return windowRevealed;
}

export function subscribeToWindowReveal(listener: () => void): () => void {
	windowRevealListeners.add(listener);
	return () => {
		windowRevealListeners.delete(listener);
	};
}
