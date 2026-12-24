import { history } from "@codemirror/commands";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { forwardRef, useCallback, useImperativeHandle, useLayoutEffect, useRef } from "react";
import { applyDomSpellCheck, useRawMarkdownSettings } from "../hooks/useEditorSpellCheck";
import {
	createRawMarkdownExtensions,
	createRawMarkdownVimMode,
	externalRawMarkdownUpdate,
} from "./extensions";
import { rawMarkdownLivePreview } from "./livePresentation";
import type { RawMarkdownEditorHandle } from "./types";

const RAW_MARKDOWN_CHANGE_DEBOUNCE_MS = 120;

function diffMarkdownChange(current: string, next: string) {
	let from = 0;
	const maxPrefix = Math.min(current.length, next.length);
	while (from < maxPrefix && current[from] === next[from]) from += 1;
	let currentEnd = current.length;
	let nextEnd = next.length;
	while (currentEnd > from && nextEnd > from && current[currentEnd - 1] === next[nextEnd - 1]) {
		currentEnd -= 1;
		nextEnd -= 1;
	}
	return { from, to: currentEnd, insert: next.slice(from, nextEnd) };
}

interface RawMarkdownEditorProps {
	markdown: string;
	relPath?: string;
	onChange: (markdown: string) => void;
}

export const RawMarkdownEditor = forwardRef<RawMarkdownEditorHandle, RawMarkdownEditorProps>(
	function RawMarkdownEditor({ markdown, relPath, onChange }, forwardedRef) {
		const hostRef = useRef<HTMLDivElement | null>(null);
		const viewRef = useRef<EditorView | null>(null);
		const onChangeRef = useRef(onChange);
		const initialMarkdownRef = useRef(markdown);
		const previousRelPathRef = useRef(relPath);
		const relPathRef = useRef(relPath);
		const changeTimerRef = useRef<number | null>(null);
		const hasPendingChangeRef = useRef(false);
		const lastEmittedMarkdownRef = useRef(markdown);
		const vimModeCompartmentRef = useRef(new Compartment());
		const livePreviewCompartmentRef = useRef(new Compartment());
		const historyCompartmentRef = useRef(new Compartment());
		const {
			spellCheck: spellCheckEnabled,
			rawMarkdownVimMode: vimModeEnabled,
			rawMarkdownLivePreview: livePreviewEnabled,
		} = useRawMarkdownSettings();
		const vimModeEnabledRef = useRef(vimModeEnabled);
		vimModeEnabledRef.current = vimModeEnabled;

		onChangeRef.current = onChange;
		relPathRef.current = relPath;

		const flushPendingChange = useCallback(() => {
			if (changeTimerRef.current !== null) {
				window.clearTimeout(changeTimerRef.current);
				changeTimerRef.current = null;
			}
			if (!hasPendingChangeRef.current) return;
			hasPendingChangeRef.current = false;
			const currentView = viewRef.current;
			if (!currentView) return;
			const nextMarkdown = currentView.state.doc.toString();
			lastEmittedMarkdownRef.current = nextMarkdown;
			onChangeRef.current(nextMarkdown);
		}, []);

		useLayoutEffect(() => {
			const host = hostRef.current;
			if (!host) return;
			const view = new EditorView({
				parent: host,
				state: EditorState.create({
					doc: initialMarkdownRef.current,
					extensions: createRawMarkdownExtensions(
						() => {
							hasPendingChangeRef.current = true;
							if (changeTimerRef.current !== null) {
								window.clearTimeout(changeTimerRef.current);
							}
							changeTimerRef.current = window.setTimeout(
								flushPendingChange,
								RAW_MARKDOWN_CHANGE_DEBOUNCE_MS,
							);
						},
						() => relPathRef.current ?? "",
						[
							vimModeCompartmentRef.current.of(createRawMarkdownVimMode(vimModeEnabledRef.current)),
							livePreviewCompartmentRef.current.of(rawMarkdownLivePreview.of(false)),
							historyCompartmentRef.current.of(history()),
						],
					),
				}),
			});
			viewRef.current = view;

			return () => {
				flushPendingChange();
				viewRef.current = null;
				view.destroy();
			};
		}, [flushPendingChange]);

		// CodeMirror owns this DOM and its extensions. Synchronize each setting
		// independently so presentation changes preserve Vim mode and undo history.
		useLayoutEffect(() => {
			applyDomSpellCheck(viewRef.current?.contentDOM, spellCheckEnabled);
		}, [spellCheckEnabled]);

		useLayoutEffect(() => {
			viewRef.current?.dispatch({
				effects: vimModeCompartmentRef.current.reconfigure(
					createRawMarkdownVimMode(vimModeEnabled),
				),
			});
		}, [vimModeEnabled]);

		useLayoutEffect(() => {
			viewRef.current?.dispatch({
				effects: livePreviewCompartmentRef.current.reconfigure(
					rawMarkdownLivePreview.of(livePreviewEnabled),
				),
			});
		}, [livePreviewEnabled]);

		useLayoutEffect(() => {
			const view = viewRef.current;
			if (!view) return;
			const didChangeDocument = previousRelPathRef.current !== relPath;
			previousRelPathRef.current = relPath;

			if (markdown === lastEmittedMarkdownRef.current && !didChangeDocument) {
				return;
			}
			const currentMarkdown = view.state.doc.toString();
			lastEmittedMarkdownRef.current = markdown;
			if (changeTimerRef.current !== null) {
				window.clearTimeout(changeTimerRef.current);
				changeTimerRef.current = null;
			}
			hasPendingChangeRef.current = false;

			const currentSelection = view.state.selection.main;
			const nextLength = markdown.length;
			const selection = didChangeDocument
				? { anchor: 0 }
				: {
						anchor: Math.min(currentSelection.anchor, nextLength),
						head: Math.min(currentSelection.head, nextLength),
					};
			view.dispatch({
				changes:
					currentMarkdown === markdown ? undefined : diffMarkdownChange(currentMarkdown, markdown),
				selection,
				effects: [
					historyCompartmentRef.current.reconfigure([]),
					...(didChangeDocument ? [EditorView.scrollIntoView(0, { y: "start" })] : []),
				],
				annotations: externalRawMarkdownUpdate.of(true),
			});
			view.dispatch({ effects: historyCompartmentRef.current.reconfigure(history()) });
		}, [markdown, relPath]);

		useImperativeHandle(
			forwardedRef,
			() => ({
				flushPendingChange,
				focus: () => viewRef.current?.focus(),
				getMarkdown: () => viewRef.current?.state.doc.toString() ?? "",
				getSelectedText: () => {
					const view = viewRef.current;
					if (!view) return "";
					const { from, to } = view.state.selection.main;
					return view.state.doc.sliceString(from, to);
				},
				selectRange: (from, to) => {
					const view = viewRef.current;
					if (!view) return;
					const documentLength = view.state.doc.length;
					const safeFrom = Math.max(0, Math.min(from, documentLength));
					const safeTo = Math.max(safeFrom, Math.min(to, documentLength));
					view.dispatch({
						selection: { anchor: safeFrom, head: safeTo },
						effects: EditorView.scrollIntoView(safeFrom, { y: "center" }),
					});
					view.focus();
				},
			}),
			[flushPendingChange],
		);

		return <div ref={hostRef} className="rfNodeNoteEditorRaw" />;
	},
);
