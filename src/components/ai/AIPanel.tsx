import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { cn } from "@/lib/utils";
import { ChatAdd01Icon, LayoutAlignRightIcon } from "@hugeicons/core-free-icons";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAISidebarContext, useUILayoutContext } from "../../contexts";
import { extractErrorMessage } from "../../lib/errorUtils";
import type { AiStoredToolEvent } from "../../lib/tauri";
import { onWindowDragMouseDown } from "../../utils/window";
import { ChevronDown, Settings as SettingsIcon, X } from "../Icons";
import { useShortcutBindings } from "../../hooks/useShortcutBindings";
import { Tooltip } from "../ui/Tooltip";
import { Button } from "../ui/shadcn/button";
import type { AIActivityTimelineEvent } from "./AIActivityTimeline";
import { AIChatThread } from "./AIChatThread";
import { AIComposer } from "./AIComposer";
import { AIHistoryPanel } from "./AIHistoryPanel";
import {
	AI_CONTEXT_ATTACH_EVENT,
	type AiContextAttachDetail,
	type AiSelectionContext,
	consumePendingAiPrompt,
	consumePendingAiSelectionContext,
} from "./aiContextEvents";
import { canvasSystemPrompt, messageText, parseAddTrigger } from "./aiPanelConstants";
import { setActiveAiHistoryJobId, useAiPanelSession } from "./aiPanelSession";
import { useAiActions } from "./hooks/useAiActions";
import { type UIMessage, useAIConversation } from "./hooks/useRigChat";
import { useAiContext } from "./useAiContext";
import { useAiHistory, useRestoredAiChat } from "./useAiHistory";
import { useAiProfiles } from "./useAiProfiles";

const CHIP_MARKER_RE = /\uE000[^\uE001]*\uE001|\uE000|\uE001/g;

type AIPanelProps = { surface: "sidebar"; onClose: () => void } | { surface: "agent" };

function timelineFromStoredToolEvents(toolEvents: AiStoredToolEvent[]): AIActivityTimelineEvent[] {
	return toolEvents
		.filter((event) => event.phase === "result")
		.map((event) => ({
			kind: "citation",
			payload: event.payload,
		}));
}

function stripChipMarkers(text: string): string {
	return text.replace(CHIP_MARKER_RE, "");
}

export function AIPanel(props: AIPanelProps) {
	const { t } = useTranslation("editor");
	const { t: tShell } = useTranslation("shell");
	const { getBinding } = useShortcutBindings();
	const { aiAssistantMode } = useAISidebarContext();
	const { activeMarkdownTabPath, openSettings } = useUILayoutContext();
	const isChatMode = aiAssistantMode === "chat";

	const [input, setInput] = useState("");
	const [addPanelOpen, setAddPanelOpen] = useState(false);
	const [addPanelQuery, setAddPanelQuery] = useState("");
	const [historyExpanded, setHistoryExpanded] = useState(false);
	const [showScrollFab, setShowScrollFab] = useState(false);
	const [selectionContext, setSelectionContext] = useState<AiSelectionContext | null>(null);
	const [selectionMessageBaseline, setSelectionMessageBaseline] = useState(0);
	const [hydratedJobId, setHydratedJobId] = useState<string | null>(null);

	const session = useAiPanelSession();
	const history = useAiHistory(14, { enabled: historyExpanded });
	const { chat, toolEvents } = useAIConversation();
	const shouldRestore =
		Boolean(session.jobId) &&
		chat.messages.length === 0 &&
		chat.status === "ready" &&
		hydratedJobId !== session.jobId;
	const restored = useRestoredAiChat(shouldRestore ? session.jobId : null);
	const profiles = useAiProfiles();
	const trigger = parseAddTrigger(input);
	const showAddPanel = addPanelOpen || Boolean(trigger);
	const panelQuery = addPanelOpen ? addPanelQuery : (trigger?.query ?? "");
	const context = useAiContext(panelQuery);
	const actions = useAiActions(chat);

	if (restored && session.jobId && hydratedJobId !== session.jobId) {
		setHydratedJobId(session.jobId);
		chat.setThreadId(session.jobId);
		chat.setMessages(restored.messages);
		toolEvents.resetToolState();
		toolEvents.setResponsePhase("idle");
		toolEvents.setActivityTimeline(timelineFromStoredToolEvents(restored.toolEvents));
		chat.clearError();
	}

	const composerInputRef = useRef<HTMLDivElement | null>(null);

	useEffect(() => {
		const attachSelection = (selection: AiSelectionContext) => {
			setSelectionContext(selection);
			setSelectionMessageBaseline(chat.messages.length);
		};
		const draftPrompt = (prompt: string) => {
			setInput((prev) => (prev.trim() ? `${prev.trimEnd()} ${prompt}` : prompt));
			window.requestAnimationFrame(() => composerInputRef.current?.focus());
		};
		const onAttach = (event: Event) => {
			const detail = (event as CustomEvent<AiContextAttachDetail>).detail;
			if (detail?.prompt && props.surface !== "sidebar") return;
			if (detail?.selection) {
				consumePendingAiSelectionContext();
				attachSelection(detail.selection);
			}
			if (detail?.prompt) {
				consumePendingAiPrompt();
				draftPrompt(detail.prompt);
			}
			const paths = detail?.paths ?? [];
			for (const path of paths) {
				context.addContext("file", path);
				const marker = `\uE000file${path}\uE001`;
				setInput((prev) =>
					prev.includes(marker) ? prev : `${prev}${prev && !/\s$/.test(prev) ? " " : ""}${marker} `,
				);
			}
			setAddPanelOpen(false);
			setAddPanelQuery("");
			window.requestAnimationFrame(() => composerInputRef.current?.focus());
		};
		window.addEventListener(AI_CONTEXT_ATTACH_EVENT, onAttach);
		const pendingSelection = consumePendingAiSelectionContext();
		if (pendingSelection) attachSelection(pendingSelection);
		const pendingPrompt = props.surface === "sidebar" ? consumePendingAiPrompt() : null;
		if (pendingPrompt) draftPrompt(pendingPrompt);
		return () => window.removeEventListener(AI_CONTEXT_ATTACH_EVENT, onAttach);
	}, [chat.messages.length, context.addContext, props.surface]);

	const canSend =
		!toolEvents.isAwaitingResponse &&
		Boolean(stripChipMarkers(input).trim()) &&
		Boolean(profiles.activeProfileId);
	const showDraftActivity =
		!toolEvents.isAwaitingResponse && Boolean(stripChipMarkers(input).trim());
	const activeProvider = profiles.activeProfile?.provider;
	const sendWithCurrentContext = useCallback(
		async (text: string, thread: UIMessage[]) => {
			const trimmed = text.trim();
			const sanitized = stripChipMarkers(trimmed).trim();
			if (!sanitized || !profiles.activeProfileId) return false;
			toolEvents.setResponsePhase("submitted");
			toolEvents.resetToolState();
			let built: Awaited<ReturnType<typeof context.ensurePayload>>;
			try {
				built = await context.ensurePayload(selectionContext ?? undefined);
			} catch {
				toolEvents.setResponsePhase("idle");
				return false;
			}
			void chat.sendMessage(
				{ text: sanitized, context: built.attachments },
				{
					body: {
						profile_id: profiles.activeProfileId ?? undefined,
						provider: activeProvider,
						mode: aiAssistantMode,
						context: built.payload || undefined,
						context_manifest: built.manifest ?? undefined,
						system_prompt: canvasSystemPrompt(sanitized, thread),
						audit: true,
					},
				},
			);
			return true;
		},
		[
			activeProvider,
			aiAssistantMode,
			chat,
			context,
			profiles.activeProfileId,
			selectionContext,
			toolEvents,
		],
	);

	const handleSend = useCallback(async () => {
		const text = context.resolveMentionsFromInput(input);
		const sanitized = stripChipMarkers(text).trim();
		if (!sanitized || toolEvents.isAwaitingResponse || !profiles.activeProfileId) {
			return;
		}
		actions.setAssistantActionError("");
		toolEvents.setResponsePhase("submitted");
		toolEvents.resetToolState();
		setInput("");
		let built: Awaited<ReturnType<typeof context.ensurePayload>>;
		try {
			built = await context.ensurePayload(selectionContext ?? undefined);
		} catch (error) {
			toolEvents.setResponsePhase("idle");
			actions.setAssistantActionError(extractErrorMessage(error));
			setInput(text);
			return;
		}
		void chat.sendMessage(
			{ text: sanitized, context: built.attachments },
			{
				body: {
					profile_id: profiles.activeProfileId ?? undefined,
					provider: activeProvider,
					mode: aiAssistantMode,
					context: built.payload || undefined,
					context_manifest: built.manifest ?? undefined,
					system_prompt: canvasSystemPrompt(sanitized, chat.messages),
					audit: true,
				},
			},
		);
	}, [
		actions,
		aiAssistantMode,
		chat,
		context,
		input,
		profiles.activeProfileId,
		activeProvider,
		selectionContext,
		toolEvents,
	]);

	const handleRetry = useMemo(
		() => actions.createRetryHandler(sendWithCurrentContext, context.payloadError),
		[actions, sendWithCurrentContext, context.payloadError],
	);

	const handleAddContext = useCallback(
		(kind: "folder" | "file", path: string) => {
			context.addContext(kind, path);
			const marker = `\uE000${kind}${path}\uE001`;
			if (trigger) {
				setInput((prev) => {
					const before = prev.slice(0, trigger.start).trimEnd();
					const after = prev.slice(trigger.end).replace(/^\s+/, "");
					const parts = prev.includes(marker) ? [before, after] : [before, marker, after];
					return parts.filter(Boolean).join(" ");
				});
			} else {
				setInput((prev) =>
					prev.includes(marker) ? prev : `${prev}${prev && !/\s$/.test(prev) ? " " : ""}${marker} `,
				);
			}
			setAddPanelOpen(false);
			setAddPanelQuery("");
		},
		[context.addContext, trigger],
	);

	const handleRemoveContext = useCallback(
		(kind: "folder" | "file", path: string) => {
			context.removeContext(kind, path);
			const marker = `\uE000${kind}${path}\uE001`;
			setInput((prev) => {
				const markerIndex = prev.indexOf(marker);
				if (markerIndex === -1) return prev;
				const before = prev.slice(0, markerIndex);
				const after = prev.slice(markerIndex + marker.length);
				if (!before) return after.replace(/^[ \t]+/, "");
				if (!after) return before.replace(/[ \t]+$/, "");
				return `${before.replace(/[ \t]+$/, "")} ${after.replace(/^[ \t]+/, "")}`;
			});
		},
		[context.removeContext],
	);

	const handleLoadHistory = useCallback(
		async (jobId: string) => {
			if (chat.status === "submitted" || chat.status === "streaming") {
				chat.stop();
			}
			const loaded = await history.loadChatMessages(jobId);
			if (!loaded) return;
			setActiveAiHistoryJobId(jobId);
			setHydratedJobId(jobId);
			toolEvents.resetToolState();
			toolEvents.setResponsePhase("idle");
			toolEvents.setActivityTimeline(timelineFromStoredToolEvents(loaded.toolEvents));
			chat.setThreadId(jobId);
			chat.setMessages(loaded.messages);
			chat.clearError();
			setSelectionContext(null);
		},
		[
			chat,
			history.loadChatMessages,
			toolEvents.resetToolState,
			toolEvents.setResponsePhase,
			toolEvents.setActivityTimeline,
		],
	);

	const handleNewChat = useCallback(() => {
		if (chat.status === "streaming" || chat.status === "submitted") {
			chat.stop();
		}
		toolEvents.resetToolState();
		toolEvents.setResponsePhase("idle");
		setInput("");
		actions.setAssistantActionError("");
		chat.setThreadId(null);
		chat.setMessages([]);
		chat.clearError();
		setSelectionMessageBaseline(0);
		setHydratedJobId(null);
		setActiveAiHistoryJobId(null);
	}, [actions, chat, toolEvents]);

	const latestSelectionAssistantText = useMemo(() => {
		for (let index = chat.messages.length - 1; index >= selectionMessageBaseline; index -= 1) {
			const message = chat.messages[index];
			if (message?.role === "assistant") return messageText(message).trim();
		}
		return "";
	}, [chat.messages, selectionMessageBaseline]);

	const applySelectionResponse = useCallback(
		(mode: "replace" | "insert") => {
			if (!selectionContext || !latestSelectionAssistantText) return;
			const result = selectionContext.applyResponse(mode, latestSelectionAssistantText);
			if (result === "applied") {
				setSelectionContext(null);
				return;
			}
			actions.setAssistantActionError(
				t(
					result === "selection-changed"
						? "selectionAi.selectionChanged"
						: "selectionAi.applyFailed",
				),
			);
		},
		[actions, latestSelectionAssistantText, selectionContext, t],
	);

	const threadRef = useRef<HTMLDivElement>(null);
	const handleThreadScroll = useCallback(() => {
		const el = threadRef.current;
		if (!el) return;
		const distanceFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight;
		setShowScrollFab(distanceFromBottom > 120);
	}, []);
	const msgCount = chat.messages.length;
	useEffect(() => {
		const el = threadRef.current;
		if (el) {
			el.scrollTop = el.scrollHeight;
			setShowScrollFab(false);
		}
	}, [msgCount]);
	useEffect(() => {
		if (!toolEvents.isAwaitingResponse || !chat.messages.length) return;
		const el = threadRef.current;
		if (el) el.scrollTop = el.scrollHeight;
	}, [chat.messages, toolEvents.isAwaitingResponse]);

	return (
		<div
			className="aiPanel"
			data-ai-mode={aiAssistantMode}
			data-ai-surface={props.surface}
			data-window-drag-ignore
		>
			<div
				className={cn("aiPanelHeader", props.surface === "sidebar" && "drag")}
				data-tauri-drag-region={props.surface === "sidebar" ? "" : undefined}
				onMouseDown={props.surface === "sidebar" ? onWindowDragMouseDown : undefined}
			>
				<div className="aiPanelHeaderLeft">
					<button
						type="button"
						className={cn("aiPanelHistoryButton", historyExpanded && "aiPanelHistoryButton-active")}
						aria-pressed={historyExpanded}
						onClick={() => setHistoryExpanded((prev) => !prev)}
						title={tShell("ai.panel.recentChats")}
					>
						{tShell("ai.panel.recentChats")}
					</button>
				</div>
				<div className="aiPanelHeaderRight">
					<Tooltip label={tShell("ai.panel.newChat")}>
						<Button
							type="button"
							variant="ghost"
							size="icon-sm"
							data-action="new-chat"
							aria-label={tShell("ai.panel.newChat")}
							onClick={handleNewChat}
							disabled={chat.status === "streaming"}
							onPointerDown={(e: React.PointerEvent) => e.stopPropagation()}
						>
							<HugeiconsIcon icon={ChatAdd01Icon} size="var(--icon-sm)" />
						</Button>
					</Tooltip>
					<Tooltip label={tShell("ai.panel.settings")}>
						<Button
							type="button"
							variant="ghost"
							size="icon-sm"
							data-action="settings"
							aria-label={tShell("ai.panel.settings")}
							onClick={() => openSettings("ai")}
							onPointerDown={(e: React.PointerEvent) => e.stopPropagation()}
						>
							<SettingsIcon size="var(--icon-sm)" />
						</Button>
					</Tooltip>
					{props.surface === "sidebar" ? (
						<Tooltip label={tShell("ai.panel.close")} shortcut={getBinding("toggle-ai")}>
							<Button
								type="button"
								variant="ghost"
								size="icon-sm"
								data-action="minimize"
								aria-label={tShell("ai.panel.close")}
								onClick={props.onClose}
								onPointerDown={(e: React.PointerEvent) => e.stopPropagation()}
							>
								<HugeiconsIcon icon={LayoutAlignRightIcon} size="var(--icon-sm)" />
							</Button>
						</Tooltip>
					) : null}
				</div>
			</div>
			<div className="aiPanelBody">
				{historyExpanded ? (
					<AIHistoryPanel
						history={history}
						onLoadHistory={(jobId) => void handleLoadHistory(jobId)}
					/>
				) : null}
				<div className="aiChatThread" ref={threadRef} onScroll={handleThreadScroll}>
					<AIChatThread
						messages={chat.messages}
						isChatMode={isChatMode}
						isAwaitingResponse={toolEvents.isAwaitingResponse}
						chatStatus={chat.status}
						phaseStatusText={toolEvents.phaseStatusText}
						activityState={toolEvents.activityState}
						showDraftActivity={showDraftActivity}
						activityTimeline={toolEvents.activityTimeline}
						onCopy={(t) => void actions.handleCopyAssistantResponse(t)}
						onSave={(t) => void actions.handleSaveAssistantResponse(t)}
						onRetry={(i) => void handleRetry(i)}
					/>
				</div>
				{showScrollFab && (
					<Button
						type="button"
						variant="ghost"
						size="icon-sm"
						className="aiScrollFab"
						onClick={() => {
							const el = threadRef.current;
							if (el) el.scrollTo({ top: el.scrollHeight, behavior: "smooth" });
						}}
						aria-label={tShell("ai.panel.scrollToLatest")}
						title={tShell("ai.panel.scrollToLatest")}
					>
						<ChevronDown size="var(--icon-md)" />
					</Button>
				)}
				{chat.error ? (
					<div className="aiPanelError">
						<span>{chat.error.message}</span>
						<button type="button" onClick={() => chat.clearError()}>
							<X size="var(--icon-xs)" />
						</button>
					</div>
				) : null}
				{actions.assistantActionError ? (
					<div className="aiPanelError">
						<span>{actions.assistantActionError}</span>
						<button type="button" onClick={() => actions.setAssistantActionError("")}>
							<X size="var(--icon-xs)" />
						</button>
					</div>
				) : null}
				{profiles.error ? <div className="aiPanelError">{profiles.error}</div> : null}
				{history.error ? <div className="aiPanelError">{history.error}</div> : null}
				{selectionContext ? (
					<div className="aiSelectionContext">
						<div className="aiSelectionContextHeader">
							<span>{t("selectionAi.title")}</span>
							<Button
								type="button"
								variant="ghost"
								size="icon-sm"
								onClick={() => setSelectionContext(null)}
								aria-label={t("selectionAi.close")}
								title={t("selectionAi.close")}
							>
								<X size="var(--icon-xs)" />
							</Button>
						</div>
						<div className="aiSelectionContextText">{selectionContext.text}</div>
						<div className="aiSelectionActions">
							<Button
								type="button"
								variant="secondary"
								size="sm"
								disabled={toolEvents.isAwaitingResponse}
								onClick={() =>
									void sendWithCurrentContext(t("selectionAi.summarizePrompt"), chat.messages)
								}
							>
								{t("selectionAi.summarize")}
							</Button>
							<Button
								type="button"
								variant="secondary"
								size="sm"
								disabled={toolEvents.isAwaitingResponse}
								onClick={() =>
									void sendWithCurrentContext(t("selectionAi.rephrasePrompt"), chat.messages)
								}
							>
								{t("selectionAi.rephrase")}
							</Button>
							{latestSelectionAssistantText && !toolEvents.isAwaitingResponse ? (
								<>
									<Button
										type="button"
										variant="secondary"
										size="sm"
										onClick={() => applySelectionResponse("replace")}
									>
										{t("selectionAi.replace")}
									</Button>
									<Button
										type="button"
										variant="secondary"
										size="sm"
										onClick={() => applySelectionResponse("insert")}
									>
										{t("selectionAi.insertBelow")}
									</Button>
								</>
							) : null}
						</div>
					</div>
				) : null}
				<AIComposer
					input={input}
					setInput={setInput}
					isAwaitingResponse={toolEvents.isAwaitingResponse}
					isStreamingResponse={toolEvents.responsePhase === "streaming"}
					canSend={canSend}
					onSend={() => void handleSend()}
					onStop={() => chat.stop()}
					composerInputRef={composerInputRef}
					profiles={profiles}
					context={context}
					activeFilePath={activeMarkdownTabPath}
					showAddPanel={showAddPanel}
					panelQuery={panelQuery}
					addPanelOpen={addPanelOpen}
					setAddPanelOpen={setAddPanelOpen}
					setAddPanelQuery={setAddPanelQuery}
					onAddContext={handleAddContext}
					onRemoveContext={handleRemoveContext}
				/>
			</div>
		</div>
	);
}
