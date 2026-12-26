<script lang="ts">
import Button, { type ButtonSize } from "../../../lib/ui/Button.svelte";
import ButtonGroup from "../../../lib/ui/ButtonGroup.svelte";

const { size }: { size?: ButtonSize | undefined } = $props();
</script>

<ButtonGroup {size}>
	<Button joined {size}>Pull</Button>
	<Button joined {size}>Options</Button>
</ButtonGroup>
