import { useCallback, useState } from "react";

function observeSize(node: HTMLElement, onResize: () => void) {
	const observer = new ResizeObserver(onResize);
	observer.observe(node);
	return () => observer.disconnect();
}

export function useElementSize(gutter: number) {
	const [size, setSize] = useState({ width: 0, top: 0 });
	const ref = useCallback(
		(node: HTMLElement | null) => {
			if (!node) return;
			return observeSize(node, () => {
				const width = Math.max(0, node.clientWidth - gutter);
				const top = node.offsetTop;
				setSize((current) =>
					current.width === width && current.top === top ? current : { width, top },
				);
			});
		},
		[gutter],
	);
	return { ref, ...size };
}

export function useElementHeight() {
	const [height, setHeight] = useState(0);
	const ref = useCallback((node: HTMLElement | null) => {
		if (!node) return;
		return observeSize(node, () => setHeight(node.offsetHeight));
	}, []);
	return { ref, height };
}
