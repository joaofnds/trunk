<script lang="ts">
import Disclosure from "../../../lib/ui/Disclosure.svelte";
</script>

<Disclosure label="Outer">
	<Disclosure label="Inner">
		<p>The inner fine print</p>
	</Disclosure>
</Disclosure>
