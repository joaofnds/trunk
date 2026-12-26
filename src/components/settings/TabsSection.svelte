<script lang="ts">
import type { LoadedPreference } from "../../lib/settings/loaded-preference.svelte.js";
import SettingRow from "../../lib/ui/SettingRow.svelte";
import SettingsGroup from "../../lib/ui/SettingsGroup.svelte";
import Switch from "../../lib/ui/Switch.svelte";

interface Props {
	machineGrouping: LoadedPreference<boolean>;
}

const { machineGrouping }: Props = $props();

const LABEL = "Group each machine's tabs";
</script>

{#snippet whatItDoes()}
	A repository you open on another Mac joins a group named after that Mac.
	Groups already made stay when this is off.
{/snippet}

<SettingsGroup>
	<SettingRow label={LABEL} detail={whatItDoes}>
		{#snippet control()}
			<Switch
				label={LABEL}
				checked={machineGrouping.value}
				onchange={(on) => machineGrouping.choose(on)}
			/>
		{/snippet}
	</SettingRow>
</SettingsGroup>
