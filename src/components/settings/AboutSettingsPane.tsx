import { HugeiconsIcon } from "@/components/HugeiconsIcon";
import { ListViewIcon } from "@hugeicons/core-free-icons";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useUpdaterContext } from "../../contexts";
import { GLYPH_LINKS } from "../../lib/helpMenu";
import { extractErrorMessage } from "../../lib/errorUtils";
import { useLicenseStatus } from "../../lib/license";
import { CommunityActionTiles } from "../community/CommunityActionTiles";
import { useCommunityInvite } from "../community/useCommunityInvite";
import { type ReleaseChannel, loadSettings } from "../../lib/settings";
import { DURABLE_SETTINGS } from "../../lib/settings/definitions";
import type { AppInfo } from "../../lib/tauri";
import { invoke } from "../../lib/tauri";
import { Button } from "../ui/shadcn/button";
import { SettingsRow, SettingsSection, SettingsToggle } from "./SettingsScaffold";
import { AboutHero } from "./about/AboutHero";
import { useDeveloperMode } from "./useDeveloperMode";

export function AboutSettingsPane() {
	const { t } = useTranslation("settings.general");
	const { status: licenseStatus, loading: licenseLoading } = useLicenseStatus(false);
	const autoUpdater = useUpdaterContext();
	const developerMode = useDeveloperMode();
	const communityInvite = useCommunityInvite();
	const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
	const [releaseChannelState, setReleaseChannelState] = useState<ReleaseChannel>("stable");
	const releaseChannelTouchedRef = useRef(false);
	const [isSavingReleaseChannel, setIsSavingReleaseChannel] = useState(false);
	const [error, setError] = useState("");
	const [updateStatus, setUpdateStatus] = useState("");
	useEffect(() => {
		let cancelled = false;
		void (async () => {
			try {
				const info = await invoke("app_info");
				if (cancelled) return;
				setAppInfo(info);
			} catch (e) {
				if (!cancelled) {
					setError(e instanceof Error ? e.message : t("about.errors.loadInfoFailed"));
				}
			}
		})();
		return () => {
			cancelled = true;
		};
	}, [t]);

	useEffect(() => {
		let cancelled = false;
		void loadSettings()
			.then((settings) => {
				if (!cancelled && !releaseChannelTouchedRef.current) {
					setReleaseChannelState(settings.ui.releaseChannel);
				}
			})
			.catch(() => undefined);
		return () => {
			cancelled = true;
		};
	}, []);

	const handleCheckForUpdates = async () => {
		if (!licenseStatus?.can_auto_update) return;
		if (autoUpdater.isChecking) return;
		setUpdateStatus("");
		try {
			const update = await autoUpdater.checkForUpdates();
			if (!update) {
				setUpdateStatus(t("about.updates.upToDate"));
				return;
			}
			setUpdateStatus(t("about.updates.ready", { version: update.version }));
		} catch (e) {
			setUpdateStatus(e instanceof Error ? e.message : t("about.errors.checkFailed"));
		}
	};
	return (
		<div className="settingsPane aboutPane">
			{error ? <div className="settingsError">{error}</div> : null}

			<div className="settingsGrid">
				<AboutHero appInfo={appInfo} />

				<SettingsSection
					title={t("about.community.sectionTitle")}
					description={t("about.community.description")}
				>
					<div className="aboutCommunityTiles">
						<CommunityActionTiles compact />
					</div>
					{communityInvite.setEnabled.error ? (
						<div className="settingsError">
							{extractErrorMessage(communityInvite.setEnabled.error)}
						</div>
					) : null}
					<SettingsRow
						label={t("about.community.invite.label")}
						description={t("about.community.invite.description")}
						searchId="about-community-invite"
					>
						<SettingsToggle
							checked={communityInvite.enabled}
							disabled={!communityInvite.settingsLoaded || communityInvite.setEnabled.isPending}
							ariaLabel={t("about.community.invite.label")}
							onCheckedChange={(checked) => communityInvite.setEnabled.mutate(checked)}
						/>
					</SettingsRow>
				</SettingsSection>

				<SettingsSection
					title={t("about.updates.sectionTitle")}
					description={
						licenseLoading
							? t("about.updates.descriptionLoading")
							: !licenseStatus
								? t("about.updates.descriptionUnknown")
								: licenseStatus?.can_auto_update
									? t("about.updates.descriptionAuto")
									: t("about.updates.descriptionManual")
					}
				>
					{licenseLoading ? null : !licenseStatus ? (
						<SettingsRow
							label={t("about.updates.licenseStatus.label")}
							description={t("about.updates.licenseStatus.description")}
							stacked
							interactive={false}
						>
							<p className="settingsHelp">{t("about.updates.licenseStatus.unknown")}</p>
						</SettingsRow>
					) : licenseStatus.can_auto_update ? (
						<>
							<SettingsRow
								label={t("about.updates.appUpdates.label")}
								description={t("about.updates.appUpdates.description")}
							>
								<div className="settingsActions">
									<Button
										type="button"
										size="sm"
										disabled={autoUpdater.isChecking}
										onClick={() => void handleCheckForUpdates()}
									>
										{autoUpdater.isChecking
											? t("about.updates.appUpdates.checking")
											: t("about.updates.appUpdates.check")}
									</Button>
									{autoUpdater.updateReady ? (
										<Button
											type="button"
											size="sm"
											variant="secondary"
											onClick={autoUpdater.installAndRelaunch}
										>
											{autoUpdater.updateVersion
												? t("about.updates.appUpdates.installVersion", {
														version: autoUpdater.updateVersion,
													})
												: t("about.updates.appUpdates.install")}
										</Button>
									) : null}
								</div>
							</SettingsRow>
							<SettingsRow
								label={t("about.updates.alpha.label")}
								description={t("about.updates.alpha.description")}
							>
								<SettingsToggle
									checked={releaseChannelState === "alpha"}
									disabled={isSavingReleaseChannel}
									ariaLabel={t("about.updates.alpha.label")}
									onCheckedChange={(checked) => {
										const previous = releaseChannelState;
										const nextChannel: ReleaseChannel = checked ? "alpha" : "stable";
										releaseChannelTouchedRef.current = true;
										setError("");
										setUpdateStatus("");
										setReleaseChannelState(nextChannel);
										setIsSavingReleaseChannel(true);
										void DURABLE_SETTINGS.releaseChannel
											.write(nextChannel)
											.catch((cause) => {
												setReleaseChannelState(previous);
												setError(
													cause instanceof Error
														? cause.message
														: t("about.errors.saveChannelFailed"),
												);
											})
											.finally(() => {
												setIsSavingReleaseChannel(false);
											});
									}}
								/>
							</SettingsRow>
						</>
					) : (
						<SettingsRow
							label={t("about.updates.communityBuild.label")}
							description={t("about.updates.communityBuild.description")}
							stacked
							interactive={false}
						>
							<div className="settingsActions">
								<Button
									type="button"
									size="sm"
									onClick={() => void openUrl(licenseStatus.purchase_url)}
								>
									{t("license.buyOfficial")}
								</Button>
							</div>
						</SettingsRow>
					)}
					{!licenseLoading && licenseStatus?.can_auto_update && updateStatus ? (
						<SettingsRow
							label={t("about.updates.status.label")}
							description={t("about.updates.status.description")}
							stacked
							interactive={false}
						>
							<p className="settingsHelp">{updateStatus}</p>
						</SettingsRow>
					) : null}
					<SettingsRow
						label={t("about.updates.changelog.label")}
						description={t("about.updates.changelog.description")}
					>
						<div className="settingsActions">
							<Button
								type="button"
								size="sm"
								variant="secondary"
								onClick={() => void openUrl(GLYPH_LINKS.changelog)}
							>
								<HugeiconsIcon icon={ListViewIcon} size="var(--icon-md)" />
								{t("about.updates.changelog.view")}
							</Button>
						</div>
					</SettingsRow>
				</SettingsSection>

				<SettingsSection title={t("about.developerMode.sectionTitle")}>
					{developerMode.save.error ? (
						<div className="settingsError">{extractErrorMessage(developerMode.save.error)}</div>
					) : null}
					<SettingsRow
						label={t("about.developerMode.label")}
						description={t("about.developerMode.description")}
						searchId="about-developer-mode"
					>
						<SettingsToggle
							checked={developerMode.enabled}
							disabled={!developerMode.loaded || developerMode.save.isPending}
							ariaLabel={t("about.developerMode.ariaLabel")}
							onCheckedChange={(checked) => developerMode.save.mutate(checked)}
						/>
					</SettingsRow>
				</SettingsSection>
			</div>
		</div>
	);
}
