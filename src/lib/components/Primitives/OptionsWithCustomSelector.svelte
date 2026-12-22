<script lang="ts">
	type Value = $$Generic<number | string>;

	export let options: { value: Value; text: string; subText?: string }[];

	/** null while the custom option is selected, but has no usable number in it */
	export let chosenValue: Value | null;
	export let customValueAnnotation: string = '';
	export let hasCustomOption: boolean = true;
	export let wholeNumbers: boolean = false;

	let usingCustomOption: boolean = false;
	let customOption: string = '';

	$: selectedIndex = usingCustomOption
		? options.length
		: options.findIndex((e) => e.value === chosenValue);

	function applyCustomOption() {
		const num = Number(customOption);
		chosenValue = num > 0 ? (num as Value) : null;
	}

	function onCustomInput(evt: Event & { currentTarget: HTMLInputElement }) {
		const allowed = wholeNumbers ? /^\d*/ : /^\d*\.?\d*/;
		customOption = evt.currentTarget.value.match(allowed)?.[0] ?? '';
		// Svelte doesn't update the input if only the rejected characters changed
		evt.currentTarget.value = customOption;
		applyCustomOption();
	}
</script>

<div class="flex flex-col justify-center items-center">
	<div class="flex rounded-2xl h-10 gap-0.5 overflow-hidden relative">
		<div
			class="absolute -translate-x-1/2 transition-all bottom-0 h-[3px] w-10 bg-primary-light dark:bg-primary-dark rounded-t-full"
			style={`left: ${selectedIndex * 5.125 + 2.5}rem`}
		/>
		{#each options as option, index}
			<button
				on:click={() => {
					chosenValue = option.value;
					usingCustomOption = false;
				}}
				class={`${
					selectedIndex === index ? 'text-primary-light dark:text-primary-dark' : ''
				} w-20 h-full relative transition-colors flex flex-col items-center justify-center`}
			>
				<span class={`${option?.subText ? 'text-sm' : ''}`}>{option.text}</span>
				{#if option?.subText}
					<span class="text-[10px] leading-3 whitespace-nowrap">{option.subText}</span>
				{/if}
			</button>
		{/each}

		{#if hasCustomOption}
			{#if usingCustomOption}
				<div
					class="text-primary-light dark:text-primary-dark w-20 h-full flex items-center justify-center gap-[1px] relative"
				>
					<!-- svelte-ignore a11y-autofocus -->
					<input
						class="bg-transparent w-full h-full outline-none"
						style={customValueAnnotation ? 'text-align: right;' : 'text-align: center;'}
						type="text"
						inputmode="decimal"
						maxlength="4"
						autofocus
						value={customOption}
						on:input={onCustomInput}
					/>
					{#if customValueAnnotation}
						<span class="mr-4 pt-0.5">{customValueAnnotation}</span>
					{/if}
				</div>
			{:else}
				<button
					on:click={() => {
						usingCustomOption = true;
						applyCustomOption();
					}}
					class={`bg-containers-0-light dark:bg-containers-0-dark w-20 h-full`}>Custom</button
				>
			{/if}
		{/if}
	</div>
</div>
