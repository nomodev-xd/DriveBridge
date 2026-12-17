export function installRipple() {
  document.addEventListener('pointerdown', (event) => {
    const target = event.target.closest('button, summary')
    if (document.documentElement.classList.contains('still')) return
    if (!target || event.button !== 0 || target.disabled || target.matches('[role="switch"], [data-plain]')) return
    const box = target.getBoundingClientRect()
    const size = 2 * Math.hypot(box.width, box.height)
    const ripple = document.createElement('span')
    ripple.className = 'ripple'
    ripple.style.width = ripple.style.height = `${size}px`
    ripple.style.left = `${event.clientX - box.left - size / 2}px`
    ripple.style.top = `${event.clientY - box.top - size / 2}px`
    ripple.addEventListener('animationend', () => ripple.remove())
    target.append(ripple)
  })
}
