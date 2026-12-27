<script lang="ts">
import File from "@lucide/svelte/icons/file";
import GitCommitHorizontal from "@lucide/svelte/icons/git-commit-horizontal";
import MessageSquare from "@lucide/svelte/icons/message-square";
</script>

<ul aria-label="Ways to comment" class="flex flex-col gap-2 mt-2">
	<li class="flex items-center gap-2 text-body text-text">
		<MessageSquare size={14} class="text-text-subtle" aria-hidden="true" />
		Comment on selected diff lines
	</li>
	<li class="flex items-center gap-2 text-body text-text">
		<GitCommitHorizontal
			size={14}
			class="text-text-subtle"
			aria-hidden="true"
		/>
		Note on a whole commit
	</li>
	<li class="flex items-center gap-2 text-body text-text">
		<File size={14} class="text-text-subtle" aria-hidden="true" />
		Comment on any tracked file
	</li>
</ul>
