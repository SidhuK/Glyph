import { useCallback, useState } from "react";

export function useElementSize(gutter: number) {
	const [size, setSize] = useState({ width: 0, top: 0 });
	const ref = useCallback(
		(node: HTMLElement | null) => {
			if (!node) return;
			const observer = new ResizeObserver(() => {
				const width = Math.max(0, node.clientWidth - gutter);
				const top = node.offsetTop;
				setSize((current) =>
					current.width === width && current.top === top ? current : { width, top },
				);
			});
			observer.observe(node);
			return () => observer.disconnect();
		},
		[gutter],
	);
	return { ref, ...size };
}
