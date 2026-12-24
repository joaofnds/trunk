<script lang="ts">
import { onMount } from "svelte";
import RecentReposPicker from "./components/picker/RecentReposPicker.svelte";
import RepoView from "./components/repo/RepoView.svelte";
import { repoPanels } from "./components/repo/repo-panels.js";
import SettingsDialog from "./components/settings/SettingsDialog.svelte";
import Toast from "./components/Toast.svelte";
import TabBar from "./components/tabs/TabBar.svelte";
import Toolbar from "./components/toolbar/Toolbar.svelte";
import TitleBarUpdates from "./components/updates/TitleBarUpdates.svelte";
import WelcomeScreen from "./components/WelcomeScreen.svelte";
import { onAppEvent } from "./lib/app-event.js";
import { installCodeCopy } from "./lib/diff/code-copy.js";
import { installParagraphSelection } from "./lib/diff/paragraph-selection.js";
import { installSideLock } from "./lib/diff/selection-side.js";
import { ViewSettings } from "./lib/diff/view-settings.svelte.js";
import { provideFileLabelStyle } from "./lib/files/file-label-style.svelte.js";
import { copyLegacyUserWidthsOnce } from "./lib/graph/saved-column-widths.js";
import { keyInDialog } from "./lib/keyboard.js";
import { provideMachineConnections } from "./lib/machines/machine-connections.svelte.js";
import { provideMinuteClock } from "./lib/minute-clock.svelte.js";
import { repositoryName } from "./lib/path.js";
import { PaneLayout } from "./lib/repo/pane-layout.svelte.js";
import { WindowReview } from "./lib/review/window-review.svelte.js";
import { getScheduler } from "./lib/scheduler.js";
import { WindowZoom } from "./lib/settings/window-zoom.svelte.js";
import { RepositoryOpens } from "./lib/tabs/repository-opens.svelte.js";
import { TabAutofetch } from "./lib/tabs/tab-autofetch.svelte.js";
import { showClosedGroupMenu, showTabMenu } from "./lib/tabs/tab-menus.js";
import type { TabInfo } from "./lib/tabs/tab-types.js";
import { WindowTabs } from "./lib/tabs/window-tabs.svelte.js";
import { showToast } from "./lib/toast.svelte.js";
import Button from "./lib/ui/Button.svelte";
import { AppUpdates } from "./lib/updates/app-updates.svelte.js";
import { provideUpdatePreparation } from "./lib/updates/updates-context.js";
import { onWindowShortcuts } from "./lib/window-shortcuts.js";
import { WindowState } from "./lib/window-state.svelte.js";

provideFileLabelStyle();
provideMachineConnections();
onMount(() => installCodeCopy(document));
onMount(() => installSideLock(document));
onMount(() => installParagraphSelection(document));
onMount(() => void copyLegacyUserWidthsOnce());

const scheduler = getScheduler();
provideMinuteClock();
const updates = new AppUpdates({
	random: Math.random,
	startupReady: () =>
		tabs.restored &&
		viewSettings.loaded &&
		tabs.all.every((tab) => tabs.isRecovered(tab)),
});
provideUpdatePreparation(updates.preparation);
const windowState = new WindowState();
const zoom = new WindowZoom();
const viewSettings = new ViewSettings();
const review = new WindowReview();
const panes = new PaneLayout({ reviewing: () => review.open });

const frozen = () => updates.frozen;
const revealActive = () => tabBar?.revealActive();
const tabs: WindowTabs = new WindowTabs({
	scheduler,
	newId: () => crypto.randomUUID(),
	frozen,
	revealActive,
	drawable: () => viewSettings.loaded,
	opening: (tabId) => opens.isOpening(tabId),
	onunopened: (tab, error) => opens.restoreFailed(tab, error),
	onfetched: (path) => autofetch.checked(path),
});
const opens = new RepositoryOpens({ tabs, frozen, revealActive });
const autofetch = new TabAutofetch({
	scheduler,
	tabs,
	attended: () => windowState.focused && !updates.frozen,
	restarting: () => updates.frozen || updates.waiting,
});
updates.preparation.register({ capture: () => tabs.captureForUpdate() });

let tabBar: ReturnType<typeof TabBar> | undefined;
let settingsOpen = $state(false);

// Page order shows nothing here, since the views stack in one place. Moving a view when
// the strip reorders would drop its scroll offsets and its focus.
const tabViews = $derived(tabs.all.toSorted(byId));

function byId(a: TabInfo, b: TabInfo): number {
	if (a.id === b.id) return 0;

	return a.id < b.id ? -1 : 1;
}

onWindowShortcuts({
	tabs,
	opens,
	zoom,
	panes,
	frozen,
	openSettings: () => {
		settingsOpen = true;
	},
});
onAppEvent("settings-open", () => {
	if (!keyInDialog()) settingsOpen = true;
});
onAppEvent("review-toggle", () => {
	if (!updates.frozen) review.open = !review.open;
});
onAppEvent<{ repo: string }>("watch-unavailable", ({ repo }) => {
	const name = repositoryName(repo);
	showToast(
		`Changes made outside Trunk won't show in ${name} until you close it and open it again.`,
		"error",
	);
});
</script>

<div class="flex flex-col h-screen bg-bg" inert={updates.frozen}>
	<header
		data-tauri-drag-region
		class="flex items-center flex-shrink-0 box-content h-topbar border-b border-border bg-surface"
		style:padding-left="{windowState.fullscreen ? 0 : 78 / zoom.level}px"
	>
		<TabBar
			bind:this={tabBar}
			tabs={tabs.strip.tabs}
			groups={tabs.strip.groups}
			closed={tabs.strip.closed}
			machines={tabs.machines}
			activeTabId={tabs.activeId}
			isDirty={(id) => tabs.states.of(id).dirty}
			onactivate={(id) => tabs.activate(id)}
			onclose={(id, force) => {
				if (force) tabs.forceClose(id);
				else tabs.close(id);
			}}
			onnew={() => tabs.add()}
			oncontextmenu={(id) => showTabMenu(tabs, id)}
			onauxclose={(id) => tabs.close(id)}
			onarrange={(strip) => tabs.arrange(strip)}
			onungroup={(id) => tabs.ungroup(id)}
			onfold={(id) => tabs.fold(id)}
			onclosegroup={(id) => tabs.closeGroup(id)}
			onreopen={(id) => tabs.reopenGroup(id)}
			onclosedmenu={(id) => showClosedGroupMenu(tabs, id)}
			bind:editing={tabs.editingGroup}
		/>
		<div data-tauri-drag-region class="flex-1 min-w-6 h-full"></div>
		{#if tabs.active?.repoPath && tabs.repositories.isReady(tabs.active)}
			{@const activeState = tabs.states.of(tabs.activeId)}
			<Toolbar
				repoPath={tabs.active.repoPath}
				remoteState={activeState.remoteState}
				shownHeadOid={activeState.shownHead}
				reviewActive={review.open}
				reviewPanelShowing={review.panelShowing}
				reviewThreadsHidden={review.threadsHidden}
				viewCommentCount={activeState.commentCounts.view}
				reviewCommentCount={activeState.commentCounts.total}
				viewCommentTone={activeState.commentCounts.viewTone}
				reviewCommentTone={activeState.commentCounts.totalTone}
				onreviewthreadshiddenchange={(hidden) => review.hideThreads(hidden)}
			/>
		{/if}
		<TitleBarUpdates {updates} />
	</header>

	<div class="flex-1 overflow-hidden relative">
		{#if tabs.restoreError !== null}
			<div
				class="h-full flex flex-col items-center justify-center gap-3 p-4 text-body"
			>
				<p role="alert">Could not restore tabs. {tabs.restoreError}</p>
				<Button onclick={() => void tabs.restore()}>Retry opening tabs</Button>
			</div>
		{/if}
		{#each tabViews as tab (tab.id)}
			<div
				class="absolute inset-0 flex flex-col"
				class:invisible={tab.id !== tabs.activeId}
				class:pointer-events-none={tab.id !== tabs.activeId}
			>
				{#if tab.repoPath}
					{#if viewSettings.diff && tabs.isDrawn(tab)}
						{#key tab.repoPath}
							{@const tabState = tabs.states.of(tab.id)}
							<RepoView
								panels={repoPanels}
								mergePicks={tabState.mergePicks}
								repoPath={tab.repoPath}
								remoteState={tabState.remoteState}
								leftPaneWidth={panes.leftWidth}
								leftPaneCollapsed={panes.leftCollapsed}
								reviewLeftPaneCollapsed={panes.reviewLeftCollapsed}
								rightPaneWidth={panes.rightWidth}
								rightPaneCollapsed={panes.rightCollapsed}
								tabActive={tab.id === tabs.activeId}
								windowFocused={windowState.focused}
								reviewActive={review.open}
								reviewThreadsHidden={review.threadsHidden}
								threadFilter={review.threadFilter}
								onthreadfilterchange={(filter) => {
									review.threadFilter = filter;
								}}
								contentMode={viewSettings.contentMode}
								oncontentmodechange={(mode) =>
									viewSettings.changeContentMode(mode)}
								diffPreferences={viewSettings.diff}
								oncommentcountschange={(counts) => {
									tabState.commentCounts = counts;
								}}
								onshownheadchange={(oid) => {
									tabState.shownHead = oid;
								}}
								onreviewpanelshowingchange={(s) => {
									review.panelShowing = s;
								}}
								onleftpanecollapsedchange={(collapsed) =>
									panes.collapseLeft(collapsed)}
								onrightpanecollapsedchange={(collapsed) =>
									panes.collapseRight(collapsed)}
								onleftpanewidthchange={(width) => panes.resizeLeft(width)}
								onrightpanewidthchange={(width) => panes.resizeRight(width)}
								onenterreview={() => {
									review.open = true;
								}}
								onleavereview={() => {
									review.open = false;
								}}
								onready={() => {
									if (tab.repoPath) tabs.repositories.viewReady(tab);
								}}
								onrecoveryready={(error) => {
									tabState.recovery = { error };
									if (error) updates.report(error);
								}}
								ondirtychange={(counts) => {
									tabState.counted(counts);
								}}
							/>
						{/key}
					{:else}
						<div
							role="status"
							aria-label="Loading repository"
							class="flex-1 flex items-center justify-center text-text-subtle text-body"
						>
							Loading repository…
						</div>
					{/if}
				{:else}
					<WelcomeScreen
						opening={opens.openingIn(tab.id)}
						error={tabs.states.of(tab.id).openError}
						onopen={(choice) => opens.open(tab.id, choice)}
					/>
				{/if}
			</div>
		{/each}
	</div>

	{#key opens.picker}
		{#if opens.picker}
			{@const picker = opens.picker}
			<RecentReposPicker
				openingName={opens.nameOpening(picker.tabId)}
				onpick={(choice) => opens.open(picker.tabId, choice, picker)}
				onclose={() => opens.closePicker(picker)}
			/>
		{/if}
	{/key}

	{#if settingsOpen}
		<SettingsDialog
			focused={windowState.focused}
			diffPreferences={viewSettings.diff}
			onclose={() => (settingsOpen = false)}
		/>
	{/if}

	<Toast />
</div>
