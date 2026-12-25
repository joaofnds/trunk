export function importingRow(markup: string): string {
	return `<script>import Row from "./Row.svelte";</script>${markup}`;
}
