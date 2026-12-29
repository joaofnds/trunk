<script lang="ts" module>
const stay = () => undefined;
</script>

<script lang="ts">
import GitBranch from "@lucide/svelte/icons/git-branch";
import Laptop from "@lucide/svelte/icons/laptop";
import { itemAt } from "../../item-at.js";
import Button from "../Button.svelte";
import CancelConfirm from "../CancelConfirm.svelte";
import Disclosure from "../Disclosure.svelte";
import FoldChevron from "../FoldChevron.svelte";
import Popover from "../Popover.svelte";
import Progress from "../Progress.svelte";
import SectionList from "../SectionList.svelte";
import SettingRow from "../SettingRow.svelte";
import SettingsGroup from "../SettingsGroup.svelte";
import ShowMore from "../ShowMore.svelte";
import StatusDot from "../StatusDot.svelte";
import StatusLine from "../StatusLine.svelte";
import Switch from "../Switch.svelte";

const SECTIONS = [
	{ id: "sharing", name: "Sharing", icon: GitBranch },
	{ id: "mac", name: "This Mac", icon: Laptop },
];
</script>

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
				<span data-catalog-text class="text-callout font-semibold">Panel</span>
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
