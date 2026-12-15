const IDLE_TURNS_BEFORE_REVEAL = 8;

let reveal: (() => void) | null = null;
let armed = false;
let pendingWork = 0;
let idleGeneration = 0;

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

async function revealOnceIdle() {
	const generation = ++idleGeneration;
	for (let turn = 0; turn < IDLE_TURNS_BEFORE_REVEAL; turn += 1) {
		await nextEventLoopTurn();
		if (pendingWork > 0 || generation !== idleGeneration) return;
	}
	const revealNow = reveal;
	if (!revealNow) return;
	armed = false;
	reveal = null;
	revealNow();
}

export function armStartupReveal() {
	armed = true;
}

export function holdStartupReveal<T>(work: Promise<T>): Promise<T> {
	if (!armed) return work;
	pendingWork += 1;
	const release = () => {
		pendingWork -= 1;
		if (pendingWork === 0 && reveal) void revealOnceIdle();
	};
	void work.then(release, release);
	return work;
}

export function revealWhenStartupSettles(revealWindow: () => void) {
	reveal = revealWindow;
	if (pendingWork === 0) void revealOnceIdle();
}
