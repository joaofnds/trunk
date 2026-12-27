<script lang="ts">
import { type FormValues, typedInto } from "../lib/form-request.js";
import { createBranch } from "../lib/refs/checkout.js";
import InputDialog from "./InputDialog.svelte";

interface Props {
	repoPath: string;
	onclose: () => void;
}

const { repoPath, onclose }: Props = $props();

function create(values: FormValues) {
	onclose();
	void createBranch(repoPath, {
		name: typedInto(values, "name"),
		fromOid: null,
	});
}
</script>

<InputDialog
	title="Create Branch"
	confirmLabel="Create Branch"
	fields={[
		{
			key: "name",
			label: "Branch name",
			placeholder: "feature/my-branch",
			required: true,
		},
	]}
	onsubmit={create}
	oncancel={onclose}
/>
