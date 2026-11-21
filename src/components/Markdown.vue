<script setup lang="ts">
// 原 bundle 中 module 3044（vendor）末尾定义的组件，App 以
//   createVNode(Markdown, { source, class: "changelog", onClick })
// 的形式使用它：
//
//   let rq = defineComponent((e) => {
//     let t = shallowRef(new MarkdownIt(e.options ?? {}));
//     for (let r of e.plugins ?? []) t.value.use(r);
//     let r = computed(() => t.value.render(e.source));
//     return () => h("div", { innerHTML: r.value });
//   }, { props: ["source", "options", "plugins"] });
//
// 也就是：把更新日志当成 markdown 渲染（默认 html:false，原始 HTML 会被转义，
// 段落被包成 <p>…</p>\n），再写进一个 div 的 innerHTML。
import { computed, shallowRef } from 'vue'
import MarkdownIt from 'markdown-it'
import type { Options, PluginSimple } from 'markdown-it'

const props = defineProps<{
  source: string
  options?: Options
  plugins?: PluginSimple[]
}>()

const markdown = shallowRef(new MarkdownIt(props.options ?? {}))
for (const plugin of props.plugins ?? []) markdown.value.use(plugin)

const rendered = computed(() => markdown.value.render(props.source))
</script>

<template>
  <div v-html="rendered"></div>
</template>
