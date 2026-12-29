<script lang="ts" module>
import tokens from "../../tokens.css?raw";
import { itemAt } from "../item-at.js";
import { ListSearch } from "../list-search.svelte.js";
import type { ButtonSize, ButtonVariant } from "./Button.svelte";
import type { RowReveal, RowTone, RowVariant } from "./Row.svelte";
import type { RowActionTone } from "./RowAction.svelte";

const DECLARED = Array.from(
	tokens.matchAll(/^\t(--[\w-]+):/gm),
	(declaration) => itemAt(declaration, 1),
);
const COLORS = DECLARED.filter((name) => name.startsWith("--color-"));
const LANES = DECLARED.filter((name) => /^--lane-\d$/.test(name));
const SPACES = DECLARED.filter((name) => /^--space-\d$/.test(name));

const VARIANTS: readonly ButtonVariant[] = [
	"primary",
	"secondary",
	"ghost",
	"accent",
	"danger",
	"success",
	"warning",
	"incoming",
];
const SIZES: readonly ButtonSize[] = ["xs", "sm", "base", "md", "lg"];
const TONES: readonly RowActionTone[] = [
	"subtle",
	"muted",
	"text",
	"success",
	"warning",
	"danger",
	"destructive",
];
const FILES = ["src/main.rs", "src/lib.rs", "Cargo.toml"];
const REPOS = ["trunk", "dotfiles"];
const STRATEGIES = ["Fetch", "Fast-forward only", "Pull (rebase)"];
const PARENTS = ["a1b2c3d", "e4f5a6b"];
const MODES = ["Commit", "Amend", "Stash"];
const LIST_ROWS: readonly RowVariant[] = [
	"inset",
	"flush",
	"entry",
	"item",
	"parent",
];
const BAR_ROWS: readonly RowVariant[] = ["header", "band"];
const FRAMED_ROWS: readonly RowVariant[] = ["title", "divider", "fill"];
const ROW_TONES: readonly RowTone[] = ["plain", "muted", "current"];
const ROW_REVEALS: readonly RowReveal[] = ["hover", "fade", "pointer"];
const BRANCHES = ["main", "release", "feature/login"];
const LINES = [12, 13, 14];
const PANE_WIDTH = 240;
const PANE_MIN = 120;

const stay = () => undefined;
</script>

<script lang="ts">
import ArrowDown from "@lucide/svelte/icons/arrow-down";
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import Check from "@lucide/svelte/icons/check";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import Circle from "@lucide/svelte/icons/circle";
import Eye from "@lucide/svelte/icons/eye";
import EyeOff from "@lucide/svelte/icons/eye-off";
import GitBranch from "@lucide/svelte/icons/git-branch";
import GitBranchPlus from "@lucide/svelte/icons/git-branch-plus";
import GitMerge from "@lucide/svelte/icons/git-merge";
import Laptop from "@lucide/svelte/icons/laptop";
import Minus from "@lucide/svelte/icons/minus";
import Plus from "@lucide/svelte/icons/plus";
import Search from "@lucide/svelte/icons/search";
import X from "@lucide/svelte/icons/x";
import { treeIndent } from "../chrome-heights.js";
import Badge from "./Badge.svelte";
import Banner from "./Banner.svelte";
import Button from "./Button.svelte";
import ButtonGroup from "./ButtonGroup.svelte";
import CancelConfirm from "./CancelConfirm.svelte";
import Chip from "./Chip.svelte";
import Dialog from "./Dialog.svelte";
import Disclosure from "./Disclosure.svelte";
import FieldError from "./FieldError.svelte";
import FoldChevron from "./FoldChevron.svelte";
import GutterGrip from "./GutterGrip.svelte";
import HitArea from "./HitArea.svelte";
import Keycaps from "./Keycaps.svelte";
import KeyLegend from "./KeyLegend.svelte";
import LinkButton from "./LinkButton.svelte";
import ListOption from "./ListOption.svelte";
import PaletteField from "./PaletteField.svelte";
import PaneBar from "./PaneBar.svelte";
import Popover from "./Popover.svelte";
import Progress from "./Progress.svelte";
import Radio from "./Radio.svelte";
import Row from "./Row.svelte";
import RowAction from "./RowAction.svelte";
import SectionList from "./SectionList.svelte";
import SettingRow from "./SettingRow.svelte";
import SettingsGroup from "./SettingsGroup.svelte";
import ShowMore from "./ShowMore.svelte";
import Splitter from "./Splitter.svelte";
import StatusDot from "./StatusDot.svelte";
import StatusLine from "./StatusLine.svelte";
import StatusPill from "./StatusPill.svelte";
import Swatches from "./Swatches.svelte";
import Switch from "./Switch.svelte";
import Tab from "./Tab.svelte";
import TabStrip from "./TabStrip.svelte";
import TextArea from "./TextArea.svelte";
import TextField from "./TextField.svelte";
import ToastCard from "./ToastCard.svelte";

const paletteSearch = new ListSearch(() => {});
const SWATCHES = [
	{ value: "purple", name: "Purple", color: "var(--lane-3)" },
	{ value: "green", name: "Green", color: "var(--lane-4)" },
];
const SECTIONS = [
	{ id: "sharing", name: "Sharing", icon: GitBranch },
	{ id: "mac", name: "This Mac", icon: Laptop },
];
</script>

<!--
	Every token and primitive on one screen, for a human in a browser and for
	the visual suite's catalog baseline (docs/visual-regression.md). Nothing in
	the app mounts it. Text carries data-catalog-text so the capture can mask it.
-->
<div data-testid="catalog" class="flex flex-col gap-6 bg-bg p-6 text-text">
	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Color roles</h2
		>
		<ul class="grid grid-cols-6 gap-2">
			{#each COLORS as name (name)}
				<li class="flex min-w-0 items-center gap-2">
					<span
						class="size-6 shrink-0 rounded border border-border"
						style:background="var({name})"
					></span>
					<span
						data-catalog-text
						class="min-w-0 flex-1 truncate font-mono text-caption text-text-muted"
						>{name}</span
					>
				</li>
			{/each}
		</ul>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Graph lanes</h2
		>
		<ul class="flex gap-2">
			{#each LANES as name (name)}
				<li class="size-6 rounded" style:background="var({name})"></li>
			{/each}
		</ul>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Spacing</h2
		>
		<ul class="flex flex-col gap-2">
			{#each SPACES as name (name)}
				<li class="flex items-center gap-2">
					<span class="h-4 rounded bg-accent" style:width="var({name})"></span>
					<span
						data-catalog-text
						class="flex-1 font-mono text-caption text-text-muted"
						>{name}</span
					>
				</li>
			{/each}
		</ul>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Type</h2
		>
		<p data-catalog-text class="text-caption"
			>caption: The quick brown fox jumps over the lazy dog</p
		>
		<p data-catalog-text class="text-small"
			>small: The quick brown fox jumps over the lazy dog</p
		>
		<p data-catalog-text class="text-callout"
			>callout: The quick brown fox jumps over the lazy dog</p
		>
		<p data-catalog-text class="text-body"
			>body: The quick brown fox jumps over the lazy dog</p
		>
		<p data-catalog-text class="text-title"
			>title: The quick brown fox jumps over the lazy dog</p
		>
		<p data-catalog-text class="text-display"
			>display: The quick brown fox jumps over the lazy dog</p
		>
		<p data-catalog-text class="font-mono text-body"
			>mono: git rebase --interactive HEAD~3</p
		>
		<p class="grid grid-cols-3 gap-4 text-body">
			<span data-catalog-text class="font-regular">regular</span>
			<span data-catalog-text class="font-medium">medium</span>
			<span data-catalog-text class="font-semibold">semibold</span>
		</p>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Radius and elevation</h2
		>
		<div class="flex items-center gap-6">
			<div
				class="size-control-lg rounded border border-border-strong bg-surface"
			></div>
			<div class="size-control-lg rounded bg-surface-raised shadow-sm"></div>
			<div class="size-control-lg rounded bg-surface-raised shadow-md"></div>
			<div class="size-control-lg rounded bg-surface-raised shadow-lg"></div>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Button</h2
		>
		<ul class="flex flex-col gap-3">
			{#each VARIANTS as variant (variant)}
				<li class="flex items-center gap-4">
					{#each SIZES as size (size)}
						<Button {variant} {size}
							><span data-catalog-text>{variant} {size}</span></Button
						>
					{/each}
					<Button {variant} icon aria-label="Done"><Check /></Button>
					<Button {variant} icon size="xs" aria-label="Close"><X /></Button>
					<Button {variant} disabled
						><span data-catalog-text>Disabled</span></Button
					>
					<Button {variant} aria-pressed="true"
						><span data-catalog-text>Pressed</span></Button
					>
					<Button {variant} busy>Busy</Button>
					<Button {variant} icon busy aria-label="Pushing"><Check /></Button>
					<Button {variant} held><span data-catalog-text>Held</span></Button>
				</li>
			{/each}
		</ul>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>ButtonGroup</h2
		>
		<div class="flex items-center gap-4">
			<ButtonGroup>
				<Button joined><span data-catalog-text>Pull</span></Button>
				<Button joined icon size="sm" variant="ghost" aria-label="Pull options"
					><ChevronDown /></Button
				>
			</ButtonGroup>
			<ButtonGroup>
				<Button joined variant="ghost"
					><span data-catalog-text>All Threads</span></Button
				>
				<Button joined icon aria-pressed="true" aria-label="Hide review threads"
					><Check /></Button
				>
			</ButtonGroup>
			<ButtonGroup>
				<Button joined variant="accent"
					><span data-catalog-text>Take Current</span></Button
				>
				<Button joined><span data-catalog-text>Take Both</span></Button>
				<Button joined variant="incoming"
					><span data-catalog-text>Take Incoming</span></Button
				>
			</ButtonGroup>
		</div>
		<div class="flex items-center gap-4">
			{#each SIZES as size (size)}
				<ButtonGroup {size}>
					<Button joined {size} aria-pressed="true"
						><span data-catalog-text>All</span></Button
					>
					<Button joined {size}><span data-catalog-text>{size}</span></Button>
				</ButtonGroup>
			{/each}
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>LinkButton</h2
		>
		<div class="flex items-center gap-2 text-body font-semibold">
			<LinkButton mono><span data-catalog-text>a1b2c3d</span></LinkButton>
			<LinkButton
				><span data-catalog-text
					>fix the thing the summary names</span
				></LinkButton
			>
		</div>
		<div class="flex items-center gap-2 text-small">
			<LinkButton tone="muted" mono
				><span data-catalog-text>r-12</span></LinkButton
			>
			<LinkButton tone="muted"
				><span data-catalog-text
					>src/lib/ui/LinkButton.svelte:L1-L9</span
				></LinkButton
			>
		</div>
		<div class="flex items-center gap-4 text-callout">
			<LinkButton tone="accent"
				><span data-catalog-text>Clear text filter</span></LinkButton
			>
			<LinkButton tone="muted"><span data-catalog-text>Edit</span></LinkButton>
			<LinkButton tone="danger"
				><span data-catalog-text>Delete</span></LinkButton
			>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>RowAction</h2
		>
		<ul class="flex flex-col gap-2">
			{#each TONES as tone (tone)}
				<li class="flex items-center gap-4">
					<RowAction {tone} aria-label="Hide {tone}"><Eye /></RowAction>
					<RowAction {tone} size="compact" aria-label="Stage {tone}"
						><Plus /></RowAction
					>
					<span data-catalog-text class="text-caption text-text-muted"
						>{tone}</span
					>
				</li>
			{/each}
		</ul>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Row</h2
		>
		{#snippet eye()}
			<RowAction aria-label="Hide"><Eye /></RowAction>
		{/snippet}
		{#snippet stagingNow()}
			<RowAction busy tone="success" aria-label="Stage"><Plus /></RowAction>
		{/snippet}
		<div class="grid grid-cols-3 gap-4">
			<div class="flex flex-col gap-1 bg-surface py-1">
				{#each LIST_ROWS as variant (variant)}
					<Row {variant}><span data-catalog-text>{variant}</span></Row>
				{/each}
				{#each ROW_REVEALS as reveal (reveal)}
					<Row actions={eye} {reveal}
						><span data-catalog-text>{reveal}</span></Row
					>
				{/each}
				{#each ["label", "detail"] as const as actionsLine (actionsLine)}
					<Row variant="entry" actions={eye} {actionsLine} reveal="always"
						><span data-catalog-text>entry</span>
						{#snippet detail()}
							<span data-catalog-text>detail</span>
						{/snippet}</Row
					>
				{/each}
			</div>
			<div class="flex flex-col gap-1 bg-surface py-1">
				{#each ROW_TONES as tone (tone)}
					<Row {tone} actions={eye} reveal="always"
						><span data-catalog-text>{tone}</span></Row
					>
				{/each}
				<Row busy actions={stagingNow} reveal="always"
					><span data-catalog-text>busy</span></Row
				>
				<div role="listbox" aria-label="Branches" class="flex flex-col">
					{#each BRANCHES as branch, index (branch)}
						<Row variant="item" role="option" selected={index === 1}
							><span data-catalog-text>{branch}</span></Row
						>
					{/each}
				</div>
				<div role="tree" aria-label="Files" class="flex flex-col">
					<Row variant="parent" role="treeitem"
						><span data-catalog-text>src</span></Row
					>
					{#each FILES as file (file)}
						<Row variant="item" role="treeitem" indent={treeIndent(1)}
							><span data-catalog-text>{file}</span></Row
						>
					{/each}
				</div>
			</div>
			<div class="flex flex-col gap-1 bg-surface py-1">
				{#each BAR_ROWS as variant (variant)}
					<Row {variant} actions={eye} reveal="always" wrapActions
						><span data-catalog-text class="text-callout">{variant}</span></Row
					>
				{/each}
				{#each FRAMED_ROWS as variant (variant)}
					<div class="h-bar">
						<Row
							{variant}
							actions={variant === "divider" ? eye : undefined}
							reveal="always"
							><span data-catalog-text>{variant}</span></Row
						>
					</div>
				{/each}
			</div>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>ListOption</h2
		>
		<div class="flex gap-4">
			<div role="listbox" aria-label="Files" class="flex-1 text-callout">
				{#each FILES as file, index (file)}
					<ListOption selected={index === 1}
						><span data-catalog-text>{file}</span></ListOption
					>
				{/each}
			</div>
			<div role="listbox" aria-label="Recent repositories" class="flex-1">
				{#each REPOS as repo, index (repo)}
					<ListOption layout="stack" highlight="hover" selected={index === 0}>
						<span data-catalog-text class="text-body font-semibold text-text"
							>{repo}</span
						>
						<span data-catalog-text class="text-callout text-text-muted"
							>~/code/{repo}</span
						>
					</ListOption>
				{/each}
			</div>
			<div class="flex-1 text-callout">
				<Popover role="menu" aria-label="Pull options">
					{#each STRATEGIES as strategy (strategy)}
						<ListOption role="menuitem"
							><span data-catalog-text>{strategy}</span></ListOption
						>
					{/each}
				</Popover>
			</div>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Chip</h2
		>
		<div class="flex items-center gap-2">
			<Chip><ArrowUp /><span data-catalog-text>c7d8e9f</span></Chip>
			{#each PARENTS as parent, index (parent)}
				<Chip tone={index === 0 ? "accent" : "neutral"}
					><ArrowDown /><span data-catalog-text>{parent}</span></Chip
				>
			{/each}
			<Chip variant="label"><span data-catalog-text>main</span></Chip>
			<Chip tone="warning"
				><GitBranchPlus /><span data-catalog-text>no branch</span></Chip
			>
			<span class="catalog-lane flex"
				><Chip tone="lane"
					><GitBranch /><span data-catalog-text>feature</span></Chip
				></span
			>
			<span class="catalog-lane flex"
				><Chip tone="lane" aria-expanded="false"
					><span data-catalog-text>work</span
					><span class="font-regular text-text-muted" data-catalog-text
						>2</span
					></Chip
				></span
			>
			<span class="catalog-lane flex"
				><Chip tone="lane-hollow"
					><span data-catalog-text>work</span
					><span class="font-regular text-text-muted" data-catalog-text
						>2</span
					></Chip
				></span
			>
		</div>
		<div class="flex w-dialog-min items-center gap-1">
			<Chip truncate
				><GitBranch />
				<span data-catalog-text
					>feature/a-branch-name-far-too-long-for-its-row</span
				></Chip
			>
			<Chip truncate><GitBranch /><span data-catalog-text>main</span></Chip>
			<span class="catalog-lane flex min-w-0"
				><Chip variant="label" tone="lane" truncate
					><span data-catalog-text
						>origin/a-label-far-too-long-for-its-row</span
					></Chip
				></span
			>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>StatusPill</h2
		>
		<div class="flex items-center gap-2">
			<StatusPill tone="done"
				><Check /><span data-catalog-text>Taken</span></StatusPill
			>
			<span class="catalog-lane flex"
				><StatusPill tone="lane"
					><Minus />
					<span data-catalog-text>1 of 2 lines</span></StatusPill
				></span
			>
			<StatusPill
				><Circle />
				<span data-catalog-text>Unresolved</span></StatusPill
			>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Radio</h2
		>
		<div class="flex items-center gap-2">
			<Radio checked aria-label="Active review" />
			<Radio checked={false} aria-label="Make active" />
			<Radio variant="mark" checked />
			<Swatches
				label="Color"
				choices={SWATCHES}
				value="purple"
				onselect={() => {}}
			/>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Badge</h2
		>
		<div class="flex items-center gap-2">
			<Badge><span data-catalog-text>a3f9c21</span></Badge>
			<Badge variant="label"><span data-catalog-text>FHT6H3B5</span></Badge>
			<Badge variant="label" tone="muted"
				><span data-catalog-text>12</span></Badge
			>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Keycaps</h2
		>
		<div data-catalog-labels class="flex items-center gap-1">
			<Keycaps keys={["J"]} />
			<Keycaps keys={["⌘", "↵"]} />
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Tab</h2
		>
		<div class="bg-surface-raised">
			<TabStrip aria-label="Commit mode">
				{#each MODES as mode, index (mode)}
					<Tab selected={index === 1}
						><span data-catalog-text>{mode}</span></Tab
					>
				{/each}
			</TabStrip>
		</div>
		<div role="tablist" aria-label="Repositories" class="flex gap-1">
			{#each REPOS as repo, index (repo)}
				<div
					role="presentation"
					class={[
						"grid h-control shrink-0 rounded text-callout font-medium whitespace-nowrap",
						index === 0
							? "bg-surface-raised text-text-strong ring-1 ring-inset ring-border"
							: "text-text-muted hover:bg-hover hover:text-text",
					]}
				>
					<Tab variant="framed" selected={index === 0}>
						<span data-catalog-text>{repo}</span>
						{#snippet trailing()}
							<Button icon size="xs" variant="ghost" aria-label="Close {repo}"
								><X /></Button
							>
						{/snippet}
					</Tab>
				</div>
			{/each}
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>ToastCard</h2
		>
		<div class="flex flex-col gap-2 self-start">
			<ToastCard
				><span data-catalog-text>Pushed main to origin</span></ToastCard
			>
			<ToastCard tone="danger"
				><span data-catalog-text>Push rejected: fetch first</span></ToastCard
			>
			<span data-catalog-labels class="contents">
				<ToastCard tone="danger" from="atlas"
					><span data-catalog-text>Could not pop the stash</span></ToastCard
				>
			</span>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Dialog</h2
		>
		<div data-catalog-labels class="w-dialog-max">
			<Dialog variant="anchored" title="Reword Commit Message">
				<span data-catalog-text class="text-body">feat: add login</span>
				<span data-catalog-text class="text-body text-text-muted"
					>Checks the token before the session opens.</span
				>
			</Dialog>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>GutterGrip</h2
		>
		<div class="flex flex-col self-start bg-surface font-mono text-callout">
			{#each LINES as line (line)}
				<GutterGrip aria-label="Select line {line}">
					<span data-catalog-text class="px-2 text-text-subtle">{line}</span>
					<span data-catalog-text class="px-2 text-text-subtle"
						>{line + 2}</span
					>
				</GutterGrip>
			{/each}
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>HitArea</h2
		>
		<div class="flex items-center gap-4">
			<div
				class="h-control-sm rounded-full bg-accent-bg text-small text-accent"
			>
				<HitArea aria-label="main" cursor="pointer" shape="pill"
					><span data-catalog-text class="px-2">main</span></HitArea
				>
			</div>
			<div
				class="grid h-control-sm w-control-sm place-items-center bg-surface-raised text-small text-text-muted"
			>
				<span data-catalog-text class="col-start-1 row-start-1">+2</span>
				<div class="col-start-1 row-start-1 size-full">
					<HitArea aria-label="main and 2 more" />
				</div>
			</div>
			<div
				role="menu"
				aria-label="Refs on this commit"
				class="rounded border border-border bg-surface-raised px-2 py-1"
			>
				{#each BRANCHES as branch (branch)}
					<div
						class="-mx-1 h-target rounded text-small font-medium whitespace-nowrap hover:bg-hover"
					>
						<HitArea
							role="menuitem"
							aria-label={branch}
							cursor="context-menu"
							shape="row"
							><span data-catalog-text class="px-1">{branch}</span></HitArea
						>
					</div>
				{/each}
			</div>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Splitter</h2
		>
		<div class="grid grid-cols-4 gap-4">
			<div class="flex h-topbar bg-surface">
				<div class="flex-1"></div>
				<Splitter
					variant="pane"
					aria-label="Resize pane"
					value={PANE_WIDTH}
					min={PANE_MIN}
					onstep={stay}
				/>
				<div class="flex-1"></div>
			</div>
			<div class="flex h-topbar bg-surface">
				<div class="relative flex-1">
					<Splitter
						variant="column"
						aria-label="Resize column"
						value={PANE_WIDTH}
						min={PANE_MIN}
						onstep={stay}
					/>
				</div>
				<div class="flex-1"></div>
				<div class="relative flex-1">
					<Splitter
						variant="column-leading"
						aria-label="Resize trailing column"
						value={PANE_WIDTH}
						min={PANE_MIN}
						onstep={stay}
					/>
				</div>
			</div>
			<div class="flex h-topbar flex-col bg-surface">
				<div class="flex-1"></div>
				<Splitter
					variant="bar"
					aria-label="Resize form"
					value={PANE_WIDTH}
					min={PANE_MIN}
					onstep={stay}
				/>
				<div class="flex-1"></div>
			</div>
			<div class="flex h-topbar flex-col bg-surface">
				<div class="flex-1"></div>
				<Splitter variant="bar" fixed />
				<div class="flex-1"></div>
			</div>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>TextField</h2
		>
		<div class="grid grid-cols-3 gap-4">
			{#each ["sm", "md", "lg"] as const as size (size)}
				<div class="flex flex-col gap-1">
					<span data-catalog-text class="text-small text-text-muted"
						>field {size}</span
					>
					<TextField aria-label="Field {size}" {size} />
				</div>
			{/each}
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted"
					>disabled</span
				>
				<TextField aria-label="Disabled field" disabled />
			</div>
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted"
					>read-only</span
				>
				<TextField aria-label="Read-only field" readonly />
			</div>
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted"
					>invalid</span
				>
				<div>
					<TextField
						aria-label="Invalid field"
						aria-invalid
						aria-describedby="catalog-field-error"
					/>
					<FieldError id="catalog-field-error"
						><span data-catalog-text
							>A branch named 'main' already exists</span
						></FieldError
					>
				</div>
			</div>
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted">title</span>
				<TextField aria-label="Title field" variant="title" />
			</div>
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted"
					>leading glyph</span
				>
				<TextField aria-label="Field with a glyph" size="lg">
					{#snippet leading()}
						<Search size={12} />
					{/snippet}
				</TextField>
			</div>
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted"
					>trailing mark</span
				>
				<TextField aria-label="Field with a count" size="lg" prose>
					{#snippet trailing()}
						<span
							data-catalog-text
							class="font-mono text-caption text-text-subtle"
							>64/72</span
						>
					{/snippet}
				</TextField>
			</div>
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted"
					>PaletteField</span
				>
				<div class="bg-surface-raised" inert>
					<PaletteField
						aria-label="Palette field"
						search={paletteSearch}
						list={{ id: "catalog-palette", open: false, active: undefined }}
						onkeydown={() => {}}
					/>
				</div>
			</div>
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted"
					>PaletteField between two controls</span
				>
				<div class="bg-surface-raised" inert>
					<PaletteField
						aria-label="Palette field between two controls"
						search={paletteSearch}
						list={{ id: "catalog-palette", open: false, active: undefined }}
						onkeydown={() => {}}
					>
						{#snippet leading()}
							<Button icon variant="ghost" aria-label="Back"><X /></Button>
						{/snippet}
						{#snippet trailing()}
							<Button icon variant="ghost" aria-label="Show hidden"
								><Eye /></Button
							>
						{/snippet}
					</PaletteField>
				</div>
			</div>
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted">bare</span>
				<div
					class="flex items-center h-control px-3 bg-surface-chip border border-border-strong rounded"
					inert
				>
					<TextField aria-label="Bare field" variant="bare" />
				</div>
			</div>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>TextArea</h2
		>
		<div class="grid grid-cols-3 gap-4">
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted"
					>field, one row</span
				>
				<TextArea aria-label="One row" rows={1} />
			</div>
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted"
					>field, three rows</span
				>
				<TextArea aria-label="Three rows" rows={3} />
			</div>
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted"
					>disabled</span
				>
				<TextArea aria-label="Disabled area" rows={3} disabled />
			</div>
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted">fill</span>
				<div class="h-banded-lg">
					<TextArea aria-label="Filling area" fill />
				</div>
			</div>
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted">code</span>
				<div
					class="overflow-hidden rounded border border-border bg-bg font-mono text-callout leading-code"
				>
					<TextArea aria-label="Code area" variant="code" rows={3} />
				</div>
			</div>
			<div class="flex flex-col gap-1">
				<span data-catalog-text class="text-small text-text-muted">bare</span>
				<div class="bg-bg shadow-field rounded" inert>
					<TextArea aria-label="Bare area" variant="bare" rows={2} />
				</div>
			</div>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Settings</h2
		>
		<div class="flex items-center gap-4">
			<Switch label="Off" checked={false} />
			<Switch label="On" checked />
			<Switch label="Disabled off" checked={false} disabled />
			<Switch label="Disabled on" checked disabled />
			<Switch label="Turning off" checked={false} busy />
			<Switch label="Turning on" checked busy />
			<StatusDot tone="on" />
			<StatusDot tone="off" />
			<StatusDot tone="attention" />
			<StatusDot tone="fault" />
			<StatusDot tone="busy" />
		</div>
		<div data-catalog-labels class="grid grid-cols-3 gap-4">
			<SectionList
				label="Sections"
				sections={SECTIONS}
				selected={itemAt(SECTIONS, 0)}
				onselect={stay}
			/>
			<div class="col-span-2 flex flex-col gap-3 rounded bg-surface-raised p-4">
				<SettingsGroup title="Group">
					<SettingRow label="Setting">
						{#snippet leading()}
							<Laptop size={16} />
						{/snippet}
						{#snippet detail()}
							<span data-catalog-text>What it does</span>
						{/snippet}
						{#snippet control()}
							<Switch label="Setting" checked />
						{/snippet}
					</SettingRow>
					<SettingRow label="With a status">
						{#snippet control()}
							<Switch label="With a status" checked />
						{/snippet}
						{#snippet status()}
							<StatusLine tone="attention">
								<span data-catalog-text>Needs a step</span>
								{#snippet action()}
									<Button size="sm"><span data-catalog-text>Act</span></Button>
								{/snippet}
								{#snippet more()}
									<span data-catalog-text>Why</span>
								{/snippet}
							</StatusLine>
						{/snippet}
					</SettingRow>
				</SettingsGroup>
				<StatusLine tone="on"><span data-catalog-text>On</span></StatusLine>
				<StatusLine tone="off"><span data-catalog-text>Off</span></StatusLine>
				<StatusLine tone="busy"
					><span data-catalog-text>Under way</span></StatusLine
				>
				<Disclosure label="About">
					<span data-catalog-text>Folded</span>
				</Disclosure>
			</div>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Progress, folds and popovers</h2
		>
		<div class="grid grid-cols-3 gap-4">
			<div class="row-span-2 text-body">
				<Popover variant="panel">
					<span data-catalog-text class="text-callout font-semibold"
						>Panel</span
					>
					<span data-catalog-text class="text-text-muted">Downloading</span>
					<Progress value={40} label="Panel download" />
					<Button size="sm"><span data-catalog-text>Cancel</span></Button>
				</Popover>
			</div>
			{#each [0, 40, 100] as value (value)}
				<div class="flex flex-col gap-2">
					<span data-catalog-text class="text-small text-text-muted"
						>{value}%</span
					>
					<Progress {value} label="Bar at {value}%" />
					<div class="flex items-center gap-2 text-text-muted">
						<Progress {value} label="Ring at {value}%" shape="ring" />
						<FoldChevron open={value > 0} />
					</div>
				</div>
			{/each}
			<div class="flex flex-col items-start gap-2">
				<span data-catalog-text class="text-small text-text-muted">bar</span>
				<Popover variant="bar">
					<Button size="sm" variant="ghost"
						><span data-catalog-text>Comment</span></Button
					>
				</Popover>
			</div>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>ShowMore</h2
		>
		<div class="flex items-center gap-4">
			<div data-catalog-text><ShowMore open={false} /></div>
			<div data-catalog-text><ShowMore open /></div>
			<div data-catalog-text
				><ShowMore open={false} more="Show 15 more lines" /></div
			>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>CancelConfirm</h2
		>
		<div class="flex items-center gap-4">
			<div data-catalog-text>
				<CancelConfirm cancel={{}} confirm={{ label: "Save" }} />
			</div>
			<div data-catalog-text>
				<CancelConfirm
					size="sm"
					cancel={{}}
					confirm={{ label: "Delete", tone: "danger" }}
				/>
			</div>
			<div data-catalog-text>
				<CancelConfirm
					size="sm"
					cancel={{}}
					confirm={{ label: "Start Rebase", tone: "success" }}
				/>
			</div>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>Banner</h2
		>
		<div class="flex flex-col gap-2">
			<Banner tone="warning">
				{#snippet icon()}
					<GitMerge />
				{/snippet}
				<span data-catalog-text class="text-callout text-text"
					>Merging feature into main</span
				>
			</Banner>
			<Banner tone="info">
				{#snippet icon()}
					<GitBranch />
				{/snippet}
				<span data-catalog-text class="text-callout text-text"
					>Bisecting in your terminal</span
				>
			</Banner>
			<Banner tone="neutral">
				{#snippet icon()}
					<EyeOff />
				{/snippet}
				<span data-catalog-text class="text-callout text-text"
					>3 whitespace changes are hidden</span
				>
			</Banner>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>PaneBar</h2
		>
		{#snippet paneActions()}
			<Button icon size="sm" variant="ghost" aria-label="Search"
				><Search /></Button
			>
			<Button icon size="sm" variant="ghost" aria-label="Close"><X /></Button>
		{/snippet}
		<div class="flex flex-col gap-2">
			<PaneBar actions={paneActions}>
				<span data-catalog-text class="text-callout font-semibold text-text"
					>Comparing</span
				>
			</PaneBar>
			<PaneBar raised actions={paneActions}>
				<span data-catalog-text class="text-callout text-text"
					>3 files changed</span
				>
			</PaneBar>
			<PaneBar lead="mark" actions={paneActions}>
				<Badge variant="label"><span data-catalog-text>a1b2c3d</span></Badge>
			</PaneBar>
			<div class="w-1/6">
				<PaneBar wraps actions={paneActions}>
					<span data-catalog-text class="text-callout font-semibold text-text"
						>A bar with no room for both</span
					>
				</PaneBar>
			</div>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 data-catalog-text class="text-title font-semibold text-text-strong"
			>KeyLegend</h2
		>
		<div data-catalog-labels>
			<KeyLegend
				shortcuts={[
					{ keys: ["J", "K"], action: "Move" },
					{ keys: ["⌘", "↵"], action: "Save" },
					{ keys: ["esc"], action: "Close" },
				]}
			/>
		</div>
	</section>
</div>

<style>
.catalog-lane {
	--lane: var(--lane-3);
}
</style>
