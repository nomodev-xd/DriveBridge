const units = ['B', 'KB', 'MB', 'GB', 'TB']

export function size(bytes) {
  let value = bytes
  let unit = 0
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024
    unit += 1
  }
  return `${value.toFixed(unit > 1 && value < 100 ? 1 : 0)} ${units[unit]}`
}

export function ago(seconds, now) {
  const elapsed = Math.max(0, now / 1000 - seconds)
  if (elapsed < 60) return 'just now'
  if (elapsed < 3600) return `${Math.floor(elapsed / 60)} min ago`
  if (elapsed < 86400) return `${Math.floor(elapsed / 3600)} h ago`
  return day(seconds * 1000)
}

export function day(milliseconds) {
  return new Date(milliseconds).toLocaleDateString('en', { month: 'short', day: 'numeric' })
}

export function duration(seconds) {
  if (seconds < 60) return `${seconds} s`
  if (seconds < 3600) return `${Math.ceil(seconds / 60)} min`
  return `${Math.floor(seconds / 3600)} h ${Math.floor((seconds % 3600) / 60)} min`
}

export function count(value) {
  return value.toLocaleString('en')
}

export function files(value) {
  return `${count(value)} ${value === 1 ? 'file' : 'files'}`
}

export function dailyUploads(hours, now, length = 14) {
  const days = Array.from({ length }, (_, index) => {
    const date = new Date(now)
    date.setHours(0, 0, 0, 0)
    date.setDate(date.getDate() - (length - 1 - index))
    return { start: date.getTime(), files: 0, bytes: 0 }
  })
  for (const [hour, [files, bytes]] of Object.entries(hours)) {
    const time = Number(hour) * 3600000
    const target = days.findLast((item) => item.start <= time)
    if (target) {
      target.files += files
      target.bytes += bytes
    }
  }
  return days
}
