export type OnboardingFolderChoice =
	| { readonly kind: "new"; readonly name: string }
	| { readonly kind: "existing"; readonly path: string };

export interface OnboardingRequest {
	readonly folder: OnboardingFolderChoice;
	readonly keepDailyNote: boolean;
}

export type OnboardingOpenResult =
	| { readonly ok: true }
	| { readonly ok: false; readonly reason: "nameTaken" | "nameInvalid" }
	| { readonly ok: false; readonly reason: "failed"; readonly message: string };

export interface OnboardingCurrentFolder {
	readonly path: string;
	readonly keepsDailyNote: boolean;
}

export interface OnboardingProps {
	readonly currentFolder: OnboardingCurrentFolder | null;
	readonly canPlayIntro: boolean;
	readonly workspaceReady: boolean;
	readonly openWorkspace: (request: OnboardingRequest) => Promise<OnboardingOpenResult>;
	readonly onExited: () => void;
}
