import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { useTranslation } from "react-i18next";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItemIcon,
	DropdownMenuRadioGroup,
	DropdownMenuRadioItem,
	DropdownMenuTrigger,
} from "../../ui/shadcn/dropdown-menu";
import {
	PROPERTY_KINDS,
	PROPERTY_KIND_ICONS,
	type PropertyKind,
	isPropertyKind,
	propertyIcon,
} from "./constants";

interface PropertyKindBadgeProps {
	kind: string;
	locked: boolean;
	/** The property's name: known keys (title, aliases, created, status) show their own glyph. */
	propertyKey?: string;
	onSelect: (kind: PropertyKind) => void;
}

export function PropertyKindBadge({
	kind,
	locked,
	propertyKey = "",
	onSelect,
}: PropertyKindBadgeProps) {
	const resolvedKind = kind === "nested" || isPropertyKind(kind) ? kind : "text";
	const icon = propertyIcon(propertyKey, resolvedKind);
	const { t } = useTranslation("editor");
	const title = t("propertyKind.title", { label: t(`propertyKind.kinds.${resolvedKind}`) });

	if (locked) {
		return (
			<span className="notePropertyKindBadge" title={title}>
				<HugeiconsIcon icon={icon} size="var(--icon-sm)" />
			</span>
		);
	}

	return (
		<DropdownMenu>
			<DropdownMenuTrigger
				render={
					<button
						type="button"
						className="notePropertyKindBadge notePropertyKindTrigger"
						title={title}
					/>
				}
			>
				<HugeiconsIcon icon={icon} size="var(--icon-sm)" />
			</DropdownMenuTrigger>
			<DropdownMenuContent align="start" sideOffset={6}>
				<DropdownMenuRadioGroup
					value={resolvedKind}
					onValueChange={(value) => {
						if (typeof value === "string" && isPropertyKind(value)) onSelect(value);
					}}
				>
					{PROPERTY_KINDS.map((menuKind) => (
						<DropdownMenuRadioItem key={menuKind} value={menuKind} closeOnClick>
							<DropdownMenuItemIcon icon={PROPERTY_KIND_ICONS[menuKind]} />
							<span className="glyphMenuItemLabel">{t(`propertyKind.kinds.${menuKind}`)}</span>
						</DropdownMenuRadioItem>
					))}
				</DropdownMenuRadioGroup>
			</DropdownMenuContent>
		</DropdownMenu>
	);
}
