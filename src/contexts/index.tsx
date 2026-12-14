import { QueryClientProvider } from "@tanstack/react-query";
import { Component, type ErrorInfo, type ReactNode } from "react";
import type { InitialSpace } from "../lib/initialSpace";
import { queryClient } from "../lib/queryClient";
import { EditorProvider } from "./EditorContext";
import { FileTreeProvider } from "./FileTreeContext";
import { GitSyncProvider } from "./GitSyncContext";
import { SpaceProvider } from "./SpaceContext";
import { UIProvider } from "./UIContext";
export { useUpdaterContext } from "./UpdaterContext";

export { useSpace } from "./SpaceContext";
export { useFileTreeContext } from "./FileTreeContext";
export { useAISidebarContext, useDateDisplayFormat, useUILayoutContext } from "./UIContext";
export { useEditorContext, useEditorRegistration } from "./EditorContext";
export { useGitSyncContext } from "./GitSyncContext";

interface ProvidersErrorBoundaryState {
	hasError: boolean;
}

class ProvidersErrorBoundary extends Component<
	{ children: ReactNode },
	ProvidersErrorBoundaryState
> {
	state: ProvidersErrorBoundaryState = { hasError: false };

	static getDerivedStateFromError(): ProvidersErrorBoundaryState {
		return { hasError: true };
	}

	componentDidCatch(error: Error, info: ErrorInfo): void {
		console.error("AppProviders crashed", error, info);
	}

	render() {
		if (this.state.hasError) {
			return (
				<div className="mainArea mainAreaWelcome">
					<div className="welcomeSurface">
						<h1>Something went wrong</h1>
						<p>Please restart the app window.</p>
					</div>
				</div>
			);
		}
		return this.props.children;
	}
}

export function AppProviders({
	children,
	initialSpace,
}: {
	children: ReactNode;
	initialSpace: InitialSpace;
}) {
	return (
		<ProvidersErrorBoundary>
			<QueryClientProvider client={queryClient}>
				<SpaceProvider initialSpace={initialSpace}>
					<FileTreeProvider initialFileTree={initialSpace.fileTree}>
						<UIProvider initialSettings={initialSpace.settings}>
							<EditorProvider>
								<GitSyncProvider>{children}</GitSyncProvider>
							</EditorProvider>
						</UIProvider>
					</FileTreeProvider>
				</SpaceProvider>
			</QueryClientProvider>
		</ProvidersErrorBoundary>
	);
}
