<script lang="ts">
import {
	type FieldRefusal,
	type FormValues,
	typedInto,
} from "../lib/form-request.js";
import { createBranch } from "../lib/refs/checkout.js";
import InputDialog from "./InputDialog.svelte";

interface Props {
	repoPath: string;
	onclose: () => void;
}

const { repoPath, onclose }: Props = $props();

async function create(values: FormValues): Promise<FieldRefusal | null> {
	const outcome = await createBranch(repoPath, {
		name: typedInto(values, "name"),
		fromOid: null,
	});

	return typeof outcome === "string" ? null : outcome;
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
	{onclose}
/>
