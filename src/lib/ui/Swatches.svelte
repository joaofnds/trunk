<script lang="ts" module>
interface Choice<Value> {
	readonly value: Value;
	readonly name: string;
	/** Any CSS color, a lane's token among them. */
	readonly color: string;
}

const STEPS: ReadonlyMap<string, number> = new Map([
	["ArrowRight", 1],
	["ArrowDown", 1],
	["ArrowLeft", -1],
	["ArrowUp", -1],
]);
</script>

<script lang="ts" generics="Value extends string | number">
import { keyChord } from "../keyboard.js";

interface Props {
	readonly label: string;
	readonly choices: readonly Choice<Value>[];
	readonly value: Value;
	readonly onselect: (value: Value) => void;
}

const { label, choices, value, onselect }: Props = $props();

const setName = $props.id();
const radios: HTMLInputElement[] = $state([]);

const SWATCH =
	"swatch appearance-none shrink-0 rounded-full cursor-pointer " +
	"focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent";

/** WebKit's own travel between radios drops the focus ring and stops at either
 *  end. */
function travel(event: KeyboardEvent, from: number) {
	const step = STEPS.get(keyChord(event));
	if (step === undefined) return;

	event.preventDefault();
	const to = (from + step + choices.length) % choices.length;
	radios[to]?.focus();
	radios[to]?.click();
}
</script>

<!--
	A set of colors to choose one from, the lane colors a tab group can take. It
	is one Tab stop, the chosen color, and the arrow keys go round the rest,
	choosing as they go.
-->
<div role="radiogroup" aria-label={label} class="flex gap-2">
	{#each choices as choice, i (choice.value)}
		<input
			bind:this={radios[i]}
			type="radio"
			name={setName}
			tabindex={0}
			class={SWATCH}
			aria-label={choice.name}
			checked={choice.value === value}
			style:--lane={choice.color}
			onchange={() => onselect(choice.value)}
			onkeydown={(event) => travel(event, i)}
		>
	{/each}
</div>

<style>
.swatch {
	width: calc(5 * var(--u));
	height: calc(5 * var(--u));
	background: var(--lane);
}
.swatch:checked {
	box-shadow:
		0 0 0 2px var(--color-surface-raised),
		0 0 0 3px var(--color-text-strong);
}
.swatch:not(:checked):hover {
	box-shadow:
		0 0 0 2px var(--color-surface-raised),
		0 0 0 3px var(--color-text-subtle);
}
</style>
