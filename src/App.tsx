import { DragDropProvider } from "@dnd-kit/react";
import { LazyMotion, domMax } from "motion/react";
import { AIConversationProvider } from "./components/ai/hooks/useRigChat";
import { AppShell } from "./components/app/AppShell";
import { LicenseGate } from "./components/licensing/LicenseGate";
import { AppProviders, useSpace } from "./contexts";
import type { InitialSpace } from "./lib/initialSpace";

function LicensedApp() {
	const { spacePath } = useSpace();
	return (
		<AIConversationProvider key={spacePath ?? ""}>
			<DragDropProvider>
				<AppShell />
			</DragDropProvider>
		</AIConversationProvider>
	);
}

function App({ initialSpace }: { initialSpace: InitialSpace }) {
	return (
		<LazyMotion features={domMax}>
			<AppProviders initialSpace={initialSpace}>
				<LicenseGate>
					<LicensedApp />
				</LicenseGate>
			</AppProviders>
		</LazyMotion>
	);
}

export default App;
