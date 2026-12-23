<script lang="ts">
import { machineGroupingPreference } from "../../lib/settings/shared-settings.js";
import { showToast } from "../../lib/toast.svelte.js";
import SettingRow from "../../lib/ui/SettingRow.svelte";
import SettingsGroup from "../../lib/ui/SettingsGroup.svelte";
import Switch from "../../lib/ui/Switch.svelte";

const LABEL = "Group each machine's tabs";

function change(on: boolean) {
	void machineGroupingPreference
		.update(() => on)
		.catch(() => {
			showToast("Could not save the machine grouping setting", "error");
		});
}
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
				checked={$machineGroupingPreference.value}
				onchange={change}
			/>
		{/snippet}
	</SettingRow>
</SettingsGroup>
