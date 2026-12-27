<script lang="ts">
  interface Props {
    values: number[];
    max?: number;
    color?: string;
    height?: number;
  }

  let { values, max = 100, color = '#F97316', height = 48 }: Props = $props();

  const points = $derived.by(() => {
    const safeMax = Math.max(max, ...values, 1);
    const list = values.length > 1 ? values : [0, values[0] ?? 0];
    const step = 100 / (list.length - 1);
    return list
      .map((v, i) => {
        const x = i * step;
        const y = 100 - Math.min(100, Math.max(0, (v / safeMax) * 100));
        return `${x.toFixed(2)},${y.toFixed(2)}`;
      })
      .join(' ');
  });

  const areaPoints = $derived(`0,100 ${points} 100,100`);
</script>

<svg
  viewBox="0 0 100 100"
  preserveAspectRatio="none"
  class="w-full overflow-visible"
  style="height: {height}px"
>
  <polygon points={areaPoints} fill={color} fill-opacity="0.14" />
  <polyline
    fill="none"
    stroke={color}
    stroke-width="2.4"
    stroke-linecap="round"
    stroke-linejoin="round"
    vector-effect="non-scaling-stroke"
    {points}
  />
</svg>
