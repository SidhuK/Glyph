import { onWindowDragMouseDown } from "../../utils/window";

export function SidebarHeader() {
	return (
		<>
			<div
				aria-hidden="true"
				className="sidebarDragLayer"
				data-tauri-drag-region
				onMouseDown={onWindowDragMouseDown}
			/>
			<div className="sidebarHeader" data-tauri-drag-region />
		</>
	);
}
