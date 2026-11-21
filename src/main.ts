import { createApp } from 'vue'
import App from './App.vue'
import i18n from './i18n'
import './styles/index.css'

// 与 bundle 完全一致的挂载顺序与全局监听（index.pretty.js:710-714）。
createApp(App).use(i18n).mount('#root')

window.addEventListener('contextmenu', (e) => {
  e.preventDefault()
})

document.addEventListener('keydown', function (e) {
  if (e.key === 'F5' || (e.ctrlKey && e.key === 'r') || (e.metaKey && e.key === 'r')) {
    e.preventDefault()
  }
})
