const WINDOW_CHROME_ACTIONS_WIDTH_PROPERTY = "--window-chrome-actions-width";

export function trackWindowChromeActionsWidth(actions: HTMLDivElement | null) {
	const shell = actions?.parentElement;
	if (!actions || !shell) return;
	const observer = new ResizeObserver(() => {
		shell.style.setProperty(WINDOW_CHROME_ACTIONS_WIDTH_PROPERTY, `${actions.offsetWidth}px`);
	});
	observer.observe(actions);
	return () => {
		observer.disconnect();
		shell.style.removeProperty(WINDOW_CHROME_ACTIONS_WIDTH_PROPERTY);
	};
}
