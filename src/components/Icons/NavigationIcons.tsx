import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import {
	ArrowDown,
	ArrowRight,
	ArrowUpRight01Icon,
	FolderOpenIcon,
	Search as SearchIcon,
	Settings01Icon,
} from "@hugeicons/core-free-icons";
import type { ComponentProps } from "react";

export type IconProps = Omit<ComponentProps<typeof HugeiconsIcon>, "icon">;

export function withDefaultIconSize({ size = "var(--icon-md)", ...props }: IconProps): IconProps {
	return { size, ...props };
}

export const Search = (props: IconProps) => (
	<HugeiconsIcon icon={SearchIcon} {...withDefaultIconSize(props)} />
);
export const ArrowUpRight = (props: IconProps) => (
	<HugeiconsIcon icon={ArrowUpRight01Icon} {...withDefaultIconSize(props)} />
);
export const ChevronRight = (props: IconProps) => (
	<HugeiconsIcon icon={ArrowRight} {...withDefaultIconSize(props)} />
);
export const ChevronDown = (props: IconProps) => (
	<HugeiconsIcon icon={ArrowDown} {...withDefaultIconSize(props)} />
);
export const FolderOpen = (props: IconProps) => (
	<HugeiconsIcon icon={FolderOpenIcon} {...withDefaultIconSize(props)} />
);
export const Settings = (props: IconProps) => (
	<HugeiconsIcon icon={Settings01Icon} {...withDefaultIconSize(props)} />
);
