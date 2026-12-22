import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { Tag01Icon, UserIcon } from "@hugeicons/core-free-icons";
import { m } from "motion/react";
import { type CSSProperties, type MouseEvent, memo, useMemo } from "react";
import { useTranslation } from "react-i18next";
import { type TagIconOverrides, tagIconOverridesFromAppearance } from "../lib/tagIcons";
import type { PersonCount, TagAppearance, TagCount } from "../lib/tauri";
import { SidebarEmptyState } from "./app/SidebarEmptyState";
import { TagIconPicker } from "./TagIconPicker";
import { springPresets } from "./ui/animations";

interface TagsPaneProps {
	tags: TagCount[];
	people: PersonCount[];
	selectedTag: string | null;
	selectedPerson: string | null;
	onSelectTag: (tag: string) => void;
	onSelectPerson: (handle: string) => void;
	beautifulTags?: boolean;
	tagAppearance?: Record<string, TagAppearance>;
	onChangeTagIcon?: (tag: string, iconName: string | null) => Promise<void>;
	onTagContextMenu: (event: MouseEvent<HTMLElement>, tag: string) => void;
	tagsError?: string;
}

const springTransition = springPresets.bouncy;

export interface TagTreeRow {
	tag: string;
	label: string;
	totalCount: number;
	depth: number;
	isExplicit: boolean;
}

export interface PeopleRow {
	handle: string;
	count: number;
}

export function buildTagTreeRows(tags: TagCount[]): TagTreeRow[] {
	const isAncestorTag = (ancestor: string, descendant: string): boolean =>
		descendant.startsWith(`${ancestor}/`);

	return [...tags]
		.sort((left, right) => {
			if (isAncestorTag(left.tag, right.tag)) {
				return -1;
			}
			if (isAncestorTag(right.tag, left.tag)) {
				return 1;
			}

			if (right.total_count !== left.total_count) {
				return right.total_count - left.total_count;
			}

			return left.tag.localeCompare(right.tag);
		})
		.map((tag) => ({
			tag: tag.tag,
			label: tag.tag.split("/").pop() ?? tag.tag,
			totalCount: tag.total_count,
			depth: tag.depth,
			isExplicit: tag.is_explicit,
		}));
}

export function buildPeopleRows(people: PersonCount[]): PeopleRow[] {
	return [...people].sort((left, right) => left.handle.localeCompare(right.handle));
}

function tagScope(tag: string): string {
	return tag.startsWith("#") ? tag : `#${tag}`;
}

function personScope(handle: string): string {
	return handle.startsWith("@") ? handle : `@${handle}`;
}

export const TagsPane = memo(function TagsPane({
	tags,
	people,
	selectedTag,
	selectedPerson,
	onSelectTag,
	onSelectPerson,
	beautifulTags = false,
	tagAppearance = {},
	onChangeTagIcon,
	onTagContextMenu,
	tagsError = "",
}: TagsPaneProps) {
	const { t } = useTranslation("shell");
	const rows = buildTagTreeRows(tags);
	const peopleRows = buildPeopleRows(people);
	const tagIconOverrides = useMemo(
		() => tagIconOverridesFromAppearance(tagAppearance),
		[tagAppearance],
	);

	const peopleSection = peopleRows.length ? (
		<>
			<div className="tagsHeader tagsSubheader">
				<div className="tagsHeaderTitle">{t("tags.people")}</div>
			</div>
			<ul className="tagsList">
				{peopleRows.map((person) => {
					const scope = personScope(person.handle);
					const isSelected = scope === selectedPerson;
					return (
						<li key={person.handle} className="tagsItem">
							<button
								type="button"
								className="tagsButton"
								data-explicit="true"
								data-active={isSelected ? "true" : undefined}
								aria-current={isSelected ? "page" : undefined}
								onClick={() => onSelectPerson(scope)}
								title={`${scope} · ${person.count} note${person.count === 1 ? "" : "s"}`}
							>
								<HugeiconsIcon icon={UserIcon} className="tagsIcon" size="var(--icon-lg)" />
								<span className="tagsName">{person.handle}</span>
								<span className="tagsCount">{person.count}</span>
							</button>
						</li>
					);
				})}
			</ul>
		</>
	) : null;

	return (
		<m.section
			className="tagsPane"
			data-sidebar-list="tags"
			initial={{ y: 10 }}
			animate={{ y: 0 }}
			transition={springTransition}
		>
			{tagsError ? (
				<div className="tagsEmpty">{tagsError}</div>
			) : rows.length ? (
				<>
					<m.ul
						className="tagsList"
						initial="hidden"
						animate="visible"
						variants={{
							visible: { transition: { staggerChildren: 0.02 } },
							hidden: {},
						}}
					>
						{rows.map((tag) => {
							const scope = tagScope(tag.tag);
							const isSelected = scope === selectedTag;
							return (
								<m.li key={tag.tag} className="tagsItem">
									<m.div
										className="tagsButton"
										data-explicit={tag.isExplicit ? "true" : "false"}
										data-active={isSelected ? "true" : undefined}
										style={
											{
												paddingInlineStart: `${8 + tag.depth * 16}px`,
											} as CSSProperties
										}
										title={`#${tag.tag} · ${tag.totalCount} note${tag.totalCount === 1 ? "" : "s"}`}
										transition={springTransition}
										onContextMenu={(event) => onTagContextMenu(event, tag.tag)}
									>
										<TagRowIcon
											tag={tag.tag}
											beautifulTags={beautifulTags}
											overrides={tagIconOverrides}
											onChangeTagIcon={onChangeTagIcon}
										/>
										<button
											type="button"
											className="tagsMainButton"
											aria-current={isSelected ? "page" : undefined}
											onClick={() => onSelectTag(scope)}
										>
											<span className="tagsName">{tag.label}</span>
											<span className="tagsCount">{tag.totalCount}</span>
										</button>
									</m.div>
								</m.li>
							);
						})}
					</m.ul>
					{peopleSection}
				</>
			) : peopleSection ? (
				peopleSection
			) : (
				<SidebarEmptyState
					icon={Tag01Icon}
					title={t("tasks.properties.noTags")}
					hint={t("sidebar.tagsHint")}
				/>
			)}
		</m.section>
	);
});

function TagRowIcon({
	tag,
	beautifulTags,
	overrides,
	onChangeTagIcon,
}: {
	tag: string;
	beautifulTags: boolean;
	overrides: TagIconOverrides;
	onChangeTagIcon?: (tag: string, iconName: string | null) => Promise<void>;
}) {
	if (beautifulTags) {
		return (
			<TagIconPicker
				tag={tag}
				overrides={overrides}
				beautifulTagsEnabled={beautifulTags}
				className="tagsIconPicker"
				onChange={(iconName) => {
					if (!onChangeTagIcon) return;
					void onChangeTagIcon(tag, iconName).catch((error: unknown) => {
						console.error("Failed to change tag icon", error);
					});
				}}
			/>
		);
	}

	return <HugeiconsIcon icon={Tag01Icon} className="tagsIcon" size="var(--icon-lg)" />;
}
