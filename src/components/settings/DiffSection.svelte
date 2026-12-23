<script lang="ts">
import type { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import SettingRow from "../../lib/ui/SettingRow.svelte";
import SettingsGroup from "../../lib/ui/SettingsGroup.svelte";
import Switch from "../../lib/ui/Switch.svelte";

interface Props {
	/** The diff settings every tab shares. */
	preferences: DiffPreferences;
}

let { preferences }: Props = $props();

const LINE_CREDIT = "Show who changed the line you're on";
</script>

{#snippet whatItDoes()}
	Choosing a line of code reads who last changed it and names them beside the
	line. Blame in the diff's toolbar still works when this is off.
{/snippet}

<SettingsGroup>
	<SettingRow label={LINE_CREDIT} detail={whatItDoes}>
		{#snippet control()}
			<Switch
				label={LINE_CREDIT}
				checked={preferences.lineCredit}
				onchange={(on) => preferences.changeLineCredit(on)}
			/>
		{/snippet}
	</SettingRow>
</SettingsGroup>
