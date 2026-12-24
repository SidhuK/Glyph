import { DragDropProvider } from "@dnd-kit/react";
import { LazyMotion, domMax } from "motion/react";
import { useState } from "react";
import { AIConversationProvider } from "./components/ai/hooks/useRigChat";
import { AppShell } from "./components/app/AppShell";
import { LicenseGate } from "./components/licensing/LicenseGate";
import { OnboardingLayer } from "./components/onboarding/OnboardingLayer";
import { AppProviders, useSpace } from "./contexts";
import type { InitialSpace } from "./lib/initialSpace";

interface LicensedAppProps {
	onboarding: boolean;
	onOnboardingChange: (onboarding: boolean) => void;
}

function LicensedApp({ onboarding, onOnboardingChange }: LicensedAppProps) {
	const { spacePath } = useSpace();
	return (
		<>
			<div className="contents" inert={onboarding}>
				{onboarding && spacePath === null ? null : (
					<AIConversationProvider key={spacePath ?? ""}>
						<DragDropProvider>
							<AppShell
								isOnboarding={onboarding}
								onRerunOnboarding={() => onOnboardingChange(true)}
							/>
						</DragDropProvider>
					</AIConversationProvider>
				)}
			</div>
			{onboarding ? <OnboardingLayer onExited={() => onOnboardingChange(false)} /> : null}
		</>
	);
}

function App({ initialSpace }: { initialSpace: InitialSpace }) {
	const [onboarding, setOnboarding] = useState(initialSpace.showOnboarding);
	return (
		<LazyMotion features={domMax}>
			<AppProviders initialSpace={initialSpace}>
				<LicenseGate>
					<LicensedApp onboarding={onboarding} onOnboardingChange={setOnboarding} />
				</LicenseGate>
			</AppProviders>
		</LazyMotion>
	);
}

export default App;
