import { defineConfig } from '@rsbuild/core'
import { pluginVue } from '@rsbuild/plugin-vue'

// The original app was built with Rsbuild and emitted
//   dist/index.html
//   dist/static/js/vendor.<hash>.js
//   dist/static/js/index.<hash>.js
//   dist/static/css/index.<hash>.css
// so the configuration below keeps Rsbuild's default `static/` asset layout and
// only adds the `vendor` cache group that produces the second JS chunk.
export default defineConfig({
  plugins: [pluginVue()],
  source: {
    entry: {
      index: './src/main.ts',
    },
  },
  html: {
    template: './index.html',
  },
  output: {
    target: 'web',
    distPath: {
      root: 'dist',
    },
  },
  performance: {
    chunkSplit: {
      strategy: 'custom',
      splitChunks: {
        cacheGroups: {
          vendor: {
            test: /[\\/]node_modules[\\/]/,
            name: 'vendor',
            chunks: 'all',
            priority: 0,
            enforce: true,
          },
        },
      },
    },
  },
  server: {
    // tauri.conf.json -> build.devUrl
    port: 1420,
    strictPort: true,
  },
})
