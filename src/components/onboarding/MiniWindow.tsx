import { cn } from "@/lib/utils";
import type { ReactNode } from "react";
import { FOLDER_PATH } from "./FolderShape";

interface MiniWindowProps {
	tone?: "light" | "dark";
	half?: boolean;
	list?: boolean;
	framed?: boolean;
}

export function MiniWindow({ tone, half = false, list = false, framed = false }: MiniWindowProps) {
	return (
		<span
			className={cn("onboardingMini", half && "is-half", framed && "is-framed")}
			data-tone={tone}
		>
			<span className="onboardingMiniSidebar">
				<span className="onboardingMiniLine" data-kind="accent" />
				<span className="onboardingMiniLine" />
				<span className="onboardingMiniLine" />
				<span className="onboardingMiniLine" />
			</span>
			{list ? (
				<span className="onboardingMiniList">
					<span className="onboardingMiniLine" data-kind="accent" />
					<span className="onboardingMiniLine" />
					<span className="onboardingMiniLine" data-length="half" />
					<span className="onboardingMiniLine" />
					<span className="onboardingMiniLine" data-length="short" />
				</span>
			) : null}
			<span className="onboardingMiniPage">
				<span className="onboardingMiniLine" data-kind="heading" />
				<span className="onboardingMiniLine" />
				<span className="onboardingMiniLine" />
				<span className="onboardingMiniLine" data-length="half" />
			</span>
		</span>
	);
}

export function MiniScene({ children }: { children: ReactNode }) {
	return (
		<span className="onboardingTilePicture onboardingScene" aria-hidden="true">
			<svg className="onboardingSceneFolder" viewBox="60 380 900 600">
				<path d={FOLDER_PATH} />
			</svg>
			{children}
		</span>
	);
}
