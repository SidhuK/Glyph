import {
	DEFAULT_TAG_ICON_NAME,
	TAG_ICON_OPTIONS,
	type TagIconOverrides,
	isTagIconName,
	normalizeTagIconKey,
	resolveTagIconName,
} from "../lib/tagIcons";
import { AppearancePicker, AppearancePickerIconTrigger } from "./AppearancePicker";

interface TagIconPickerProps {
	tag: string;
	overrides?: TagIconOverrides | null;
	className?: string;
	onChange: (iconName: string | null) => void;
}

export function TagIconPicker({
	tag,
	overrides,
	className,
	onChange,
}: TagIconPickerProps) {
	const selectedIconName = resolveTagIconName(tag, overrides, true);
	const displayIconName = isTagIconName(selectedIconName)
		? selectedIconName
		: DEFAULT_TAG_ICON_NAME;
	return (
		<AppearancePicker
			title="Choose tag icon"
			iconValue={resolveOverrideIconName(tag, overrides)}
			iconOptions={TAG_ICON_OPTIONS}
			showDefaultIcon
			onIconChange={(iconName, option) => {
				if (iconName === null && option === null) {
					onChange(null);
					return;
				}
				if (!iconName || !option) return;
				onChange(iconName);
			}}
			trigger={(openPicker) => (
				<AppearancePickerIconTrigger
					iconName={displayIconName}
					className={className}
					label={`Choose icon for ${tag}`}
					onClick={openPicker}
				/>
			)}
		/>
	);
}

function resolveOverrideIconName(
	tag: string,
	overrides: TagIconOverrides | null | undefined,
): string | null {
	if (!overrides) return null;

	const normalizedTag = normalizeTagIconKey(tag);
	const keys = [tag, tag.trim()];
	if (normalizedTag) keys.push(normalizedTag, `#${normalizedTag}`);

	for (const key of new Set(keys.filter(Boolean))) {
		if (!Object.prototype.hasOwnProperty.call(overrides, key)) continue;
		const iconName = overrides[key];
		return typeof iconName === "string" ? iconName.trim() || null : null;
	}

	return null;
}
