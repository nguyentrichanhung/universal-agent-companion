import {
  BoxGeometry, BufferGeometry, CatmullRomCurve3, CircleGeometry, Color, CylinderGeometry, Float32BufferAttribute,
  Group, LatheGeometry, Mesh, MeshStandardMaterial, SphereGeometry, TorusGeometry, TubeGeometry, Vector2, Vector3,
} from 'three'
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js'
import type { Prop } from './types'

const cream = 0xfff1cd, gold = 0xffb637, scarlet = 0xdb2644, plum = 0x592740, ink = 0x211834

// The lion sits on the head joint. Other anchors are in v19 model space, in metres.
export function createProp(id: Prop): Group {
  const prop = new Group()
  prop.name = id
  const pieces: BufferGeometry[] = []
  function piece(geometry: BufferGeometry, tint: number, x: number, y: number, z: number) {
    const color = new Color(tint)
    const colors = new Float32Array(geometry.getAttribute('position').count * 3)
    for (let i = 0; i < colors.length; i += 3) color.toArray(colors, i)
    geometry.setAttribute('color', new Float32BufferAttribute(colors, 3))
    pieces.push(geometry.translate(x, y, z))
  }
  function oval(tint: number, x: number, y: number, z: number, w: number, h = w, d = w) {
    piece(new SphereGeometry(1, 16, 10).scale(w, h, d), tint, x, y, z)
  }
  function disc(tint: number, y: number, radius: number, height: number) {
    piece(new CylinderGeometry(radius, radius, height, 32), tint, 0, y, 0)
  }

  const material = new MeshStandardMaterial({ vertexColors: true })
  function batch(name: string, y = 0, z = 0) {
    const mesh = new Mesh(mergeGeometries(pieces), material)
    pieces.length = 0
    mesh.name = name
    mesh.position.set(0, y, z)
    prop.add(mesh)
  }

  switch (id) {
    case 'book':
      prop.position.set(0, 0.522, 0.16)
      prop.rotation.x = -0.43
      for (const side of [-1, 1]) {
        const tilt = side * 0.16
        piece(new BoxGeometry(0.15, 0.009, 0.174).rotateZ(tilt), plum, side * 0.074, -0.01, 0)
        piece(new BoxGeometry(0.144, 0.018, 0.166).rotateZ(tilt), cream, side * 0.072, 0.003, 0)
        for (let i = 0; i < 5; i++) {
          piece(new BoxGeometry(0.1, 0.001, 0.005).rotateZ(tilt), 0xc79076, side * 0.072, 0.0125, i * 0.021 - 0.045)
        }
      }
      piece(new BoxGeometry(0.016, 0.003, 0.19), scarlet, 0, 0.004, 0.009)
      break
    case 'laptop':
      prop.position.set(0, 0.473, 0.16)
      piece(new BoxGeometry(0.316, 0.014, 0.156), 0x877498, 0, 0, 0.013)
      for (let row = 0; row < 4; row++) {
        for (let col = -5; col <= 5; col++) {
          piece(new BoxGeometry(0.021, 0.005, 0.018), ink, col * 0.025, 0.01, row * 0.023 - 0.024)
        }
      }
      piece(new BoxGeometry(0.316, 0.176, 0.012).rotateX(0.25), 0xc6b2df, 0, 0.086, 0.11)
      oval(plum, 0, 0.08, 0.118, 0.023, 0.017, 0.007)
      for (const i of [-1, 0, 1]) oval(plum, 0.019 * i, 0.112 - Math.abs(i) * 0.006, 0.125, 0.008)
      break
    case 'cup': {
      const pink = 0xffa5ac
      material.roughness = 0.32
      const profile = [
        [0, -0.081], [0.029, -0.081], [0.039, -0.075], [0.046, -0.062],
        [0.052, -0.004], [0.05, 0], [0.047, -0.002], [0.045, -0.022],
      ].map(([r, y]) => new Vector2(r, y))
      piece(new LatheGeometry(profile, 32), pink, 0, 0, 0)
      piece(new TorusGeometry(0.05, 0.003, 8, 32).rotateX(Math.PI / 2), gold, 0, 0, 0)
      piece(new TorusGeometry(0.024, 0.006, 8, 24), cream, -0.059, -0.038, 0)
      disc(0x61352a, -0.013, 0.047, 0.003)
      disc(gold, -0.079, 0.035, 0.004)
      disc(cream, -0.083, 0.031, 0.004)
      oval(cream, 0, -0.045, 0.048, 0.016, 0.011, 0.004)
      for (const i of [-1, 0, 1]) {
        oval(cream, i * 0.012, -0.025 - Math.abs(i) * 0.004, 0.049 - Math.abs(i) * 0.002, 0.005)
      }
      poseCup(prop, 0)
      break
    }
    case 'cake':
      prop.position.set(0, 0.61, 0.19)
      disc(gold, 0, 0.074, 0.006)
      disc(cream, 0.005, 0.072, 0.006)
      disc(0xe5a063, 0.034, 0.056, 0.052)
      disc(scarlet, 0.033, 0.057, 0.009)
      disc(cream, 0.059, 0.059, 0.014)
      for (let i = 0; i < 10; i++) {
        const angle = i * Math.PI / 5
        oval(cream, 0.048 * Math.sin(angle), 0.066, 0.048 * Math.cos(angle), 0.013)
      }
      oval(scarlet, 0, 0.079, 0, 0.018, 0.021, 0.018)
      oval(0x518846, 0, 0.097, 0, 0.013, 0.004, 0.009)
      break
    case 'drum': {
      prop.position.set(0, 0.506, 0.216)
      prop.rotation.x = 0.42
      disc(scarlet, -0.074, 0.133, 0.144)
      for (const y of [-0.013, -0.136]) {
        disc(plum, y, 0.137, 0.02)
        disc(gold, y, 0.138, 0.008)
      }
      for (let i = 0; i < 16; i++) {
        const angle = i * Math.PI / 8
        oval(gold, 0.133 * Math.sin(angle), -0.04, 0.133 * Math.cos(angle), 0.007)
      }
      const head = new Mesh(new CircleGeometry(0.128, 32), new MeshStandardMaterial({ color: cream }))
      head.rotation.x = -Math.PI / 2
      head.name = 'drum-head'
      prop.add(head)
      break
    }
    case 'lion': {
      const lacquer = 0xda2129, jade = 0x008d86, fur = 0xfff9ec, oxblood = 0x85162e
      prop.position.set(0, 0.4, 0.06)
      material.roughness = 0.54
      function tuft(tint: number, x: number, y: number, z: number, w: number, h = w, d = w, tilt = 0) {
        piece(new SphereGeometry(1, 10, 6).scale(w, h, d).rotateZ(tilt), tint, x, y, z)
      }
      function trim(tint: number, r: number, points: number[][]) {
        const path = new CatmullRomCurve3(points.map(([x, y, z]) => new Vector3(x, y, z)))
        piece(new TubeGeometry(path, points.length * 3, r, 6), tint, 0, 0, 0)
      }
      // Concentric painted eyes turn inside the lids, including during a blink.
      for (const side of [-1, 1]) {
        for (const [radius, angle, tint] of [[0.086, 0.81, gold], [0.087, 0.71, jade], [0.088, 0.61, ink]]) {
          piece(new SphereGeometry(radius, 24, 5, 0, Math.PI * 2, 0, angle).rotateX(Math.PI / 2), tint, 0, 0, 0)
        }
        tuft(fur, -0.017, 0.021, 0.084, 0.014, 0.014, 0.004)
        tuft(fur, 0.021, -0.009, 0.085, 0.006)
        batch('lion-eye-' + side, 0.032, 0.19)
        prop.children.at(-1)!.position.x = side * 0.119

        piece(new CylinderGeometry(0.014, 0.032, 0.074, 12), lacquer, 0, -0.056, 0)
        for (let i = -2; i <= 2; i++) {
          tuft(i % 2 ? scarlet : lacquer, i * 0.012, -0.078, 0.018, 0.01, 0.03, 0.011, i * 0.09)
        }
        tuft(gold, 0, -0.014, 0, 0.023)
        tuft(jade, 0, -0.027, 0, 0.02, 0.008, 0.02)
        batch('lion-tassel-' + side, -0.141, 0.034)
        prop.children.at(-1)!.position.x = side * 0.235
      }
      for (const x of [-0.119, 0.119]) {
        piece(new SphereGeometry(0.094, 24, 10, 0, Math.PI * 2, 0, Math.PI / 2), lacquer, x, 0, 0)
        piece(new TorusGeometry(0.094, 0.005, 6, 28).rotateX(Math.PI / 2), gold, x, 0, 0)
        trim(ink, 0.006, [-2, -1, 0, 1, 2].map(i => [x + i * 0.023, 0.095 - i * i * 0.003, 0.004 - i * i * 0.004]))
      }
      batch('lion-lids', 0.032, 0.19)

      const lip = (tint: number, radius: number, y: number, z: number, arch: number) =>
        trim(tint, radius, [-2, -1, 0, 1, 2].map(i => [i * 0.09, y - i * i * arch, z - i * i * 0.016]))
      oval(oxblood, 0, 0, 0.08, 0.183, 0.018, 0.078)
      oval(scarlet, 0, 0.013, 0.104, 0.09, 0.009, 0.044)
      lip(lacquer, 0.018, -0.003, 0.15, 0.004)
      lip(fur, 0.014, -0.018, 0.148, 0.004)
      for (const side of [-1, 1]) {
        tuft(lacquer, side * 0.18, -0.019, 0.086, 0.019)
        tuft(fur, side * 0.18, -0.034, 0.084, 0.014)
      }
      batch('lion-jaw', -0.102, 0.119)

      oval(lacquer, 0, 0, -0.054, 0.284, 0.192, 0.286)
      piece(new CylinderGeometry(0.009, 0.043, 0.093, 16).rotateX(-0.45), gold, 0, 0.17, 0.126)
      tuft(jade, 0, 0.16, 0.14, 0.052, 0.022, 0.05)
      tuft(lacquer, 0, 0.211, 0.105, 0.022)
      oval(plum, 0, -0.097, 0.215, 0.185, 0.048, 0.033)
      for (const side of [-1, 1]) {
        const x = side * 0.119
        // Follow the crown so the painted scrolls stay visible through a deep bow.
        for (const [r, tint] of [[0.017, jade], [0.007, gold]]) {
          trim(tint, r, [[0.04, 0.138], [0.108, 0.104], [0.152, 0.042], [0.112, 0.008], [0.088, 0.049], [0.108, 0.066]]
            .map(([u, z]) => [side * u, 0.192 * Math.sqrt(1 - (u / 0.284) ** 2 - ((z + 0.054) / 0.286) ** 2) + 0.017 - r, z]))
        }
        tuft(gold, side * 0.26, 0.077, 0.032, 0.068, 0.1, 0.05, -side * 0.7)
        tuft(lacquer, side * 0.26, 0.077, 0.057, 0.057, 0.089, 0.04, -side * 0.7)
        tuft(oxblood, side * 0.26, 0.077, 0.076, 0.04, 0.069, 0.03, -side * 0.7)
        trim(gold, 0.007, [[side * 0.229, 0.056, 0.105], [side * 0.283, 0.105, 0.104], [side * 0.28, 0.08, 0.111]])
        for (let i = 0; i < 6; i++) {
          tuft(fur, side * (0.242 + 0.026 * Math.sin(i * 0.74)), 0.042 - i * 0.034, 0.094, 0.037, 0.062, 0.052, side * 0.45)
        }
        oval(lacquer, x, 0.032, 0.169, 0.122, 0.115, 0.081)
        oval(fur, x, 0.032, 0.19, 0.085)
        piece(new TorusGeometry(0.094, 0.01, 6, 32), ink, x, 0.032, 0.217)
        piece(new TorusGeometry(0.101, 0.007, 6, 32), gold, x, 0.032, 0.219)
        // Swept brows and paired cloud curls on the cheeks.
        for (let i = -3; i <= 3; i++) {
          const a = i * 0.39 + 0.18
          tuft(fur, x + side * 0.108 * Math.sin(a), 0.037 + 0.109 * Math.cos(a), 0.202, 0.047, 0.032, 0.043, side * (0.46 - a))
        }
        trim(lacquer, 0.009, [[side * 0.04, 0.122, 0.238], [side * 0.12, 0.151, 0.244],
          [side * 0.193, 0.13, 0.237], [side * 0.232, 0.142, 0.205]])
        tuft(lacquer, side * 0.203, -0.068, 0.166, 0.061, 0.062, 0.055)
        trim(gold, 0.009, [[side * 0.16, -0.077, 0.212], [side * 0.217, -0.039, 0.217],
          [side * 0.237, -0.073, 0.215], [side * 0.209, -0.085, 0.224], [side * 0.213, -0.064, 0.224]])
        tuft(jade, side * 0.214, -0.064, 0.221, 0.013)
        tuft(gold, side * 0.182, -0.094, 0.208, 0.021)
        tuft(lacquer, side * 0.034, -0.029, 0.267, 0.045, 0.033, 0.043, side * 0.35)
        tuft(oxblood, side * 0.037, -0.028, 0.304, 0.02, 0.013, 0.009, side * 0.45)
        tuft(ink, side * 0.035, -0.031, 0.311, 0.012, 0.008, 0.005, side * 0.45)
        for (let i = 0; i < 4; i++) {
          const u = i + 0.5
          tuft(cream, side * u * 0.038, -0.082 - u * u * 0.001, 0.274 - u * u * 0.004, 0.019, 0.019, 0.013, -side * u * 0.12)
        }
      }
      lip(fur, 0.024, -0.059, 0.262, 0.006)
      lip(lacquer, 0.011, -0.069, 0.282, 0.006)
      lip(gold, 0.006, -0.061, 0.29, 0.006)
      oval(gold, 0, 0.105, 0.209, 0.045)
      oval(jade, 0, 0.105, 0.238, 0.031)
      tuft(fur, -0.008, 0.116, 0.265, 0.008)
      batch('lion-mask')
      poseLion(prop, 0, 0)
      return prop
    }
  }
  batch(id + '-body')
  return prop
}

export function poseLion(prop: Group, jaw: number, blink: number, gaze = 0, sway = 0): void {
  for (const side of [-1, 1]) {
    prop.getObjectByName('lion-eye-' + side)!.rotation.y = 0.22 * Math.max(-1, Math.min(1, gaze)) - side * 0.055
    prop.getObjectByName('lion-tassel-' + side)!.rotation.z = 0.34 * Math.max(-1, Math.min(1, sway))
  }
  prop.getObjectByName('lion-jaw')!.rotation.x = 0.4 * Math.min(1, Math.max(0, jaw))
  prop.getObjectByName('lion-lids')!.rotation.x = Math.PI * (Math.min(1, Math.max(0, blink)) - 0.5)
}

// The rear edge of the rim meets the v19 lower lip as Rose tips her head forward 5°.
export function poseCup(prop: Group, sip: number): void {
  const t = Math.max(0, Math.min(1, sip))
  prop.position.set(0, 0.615 + 0.146 * t, 0.192 + 0.052 * t)
  prop.rotation.x = -0.36 * t
}
