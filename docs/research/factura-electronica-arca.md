# Argentina — Factura Electrónica (AFIP/ARCA)
## Investigación para el Módulo de Facturación

> Investigación para CESAR (Consorcio Expense & Service Administration Runtime)
> Nota institucional: AFIP fue reemplazada por **ARCA** (Agencia de Recaudación y Control Aduanero) por Decreto 953/2024. Las resoluciones de AFIP mantienen vigencia salvo derogación explícita.

---

## 1. Tipos de Comprobantes

Definidos por **RG 1415/2003** (texto ordenado) y reordenados por **RG 4290/2018 Art. 3**. Actualizados por **RG 5762/2025** (vigente 1/12/2025).

| Código | Tipo | Emitido Por | Emitido A | Discrimina IVA | Crédito Fiscal |
|--------|------|-------------|-----------|----------------|----------------|
| 001 | **Factura A** | Responsable Inscripto | Responsable Inscripto | Sí | Sí |
| 006 | **Factura B** | RI, Exento, Monotributista | Consumidor Final, Exento, Monotributista | No | No |
| 011 | **Factura C** | Cualquier sujeto | Consumidor Final, Exento | No | No |
| 051 | **Factura A c/leyenda "OPERACIÓN SUJETA A RETENCIÓN"** | RI (con inconsistencias fiscales) | RI | Sí | Sí |

> RG 5762/2025: La antigua "Factura M" (código 051) se redefine como Factura A con leyenda. Misma estructura, nueva descripción.

### ¿Cuál aplica a consorcios?

- **Factura B (006)**: Para expensas a consumidores finales (mayoría de propietarios)
- **Factura C (011)**: Si el consorcio es Monotributista o Exento
- **Factura A (001)**: Para locaciones comerciales a empresas Responsables Inscriptos

---

## 2. Régimen de Factura Electrónica

### Cronología

| Fecha | Resolución | Evento |
|-------|-----------|--------|
| 2003 | RG 1415 | Reglas generales de facturación |
| 2008 | RG 2485 | RECE original (optativo) |
| 2017 | **RG 4004** | **Obligatorio e-factura para locación de inmuebles** |
| 2018 | **RG 4291** | RECE consolidado — **obligatorio para todos los RI** |
| 2018 | RG 4290 | Tabla de modalidades y tipos de comprobantes |
| 2020 | RG 4892 | QR code obligatorio en representaciones gráficas |
| 2022 | RG 5198 | Facturador para Monotributistas |
| 2024 | RG 5614 | Transparencia Fiscal — mostrar IVA Contenido |
| 2025 | RG 5762 | Reemplazo Factura M; simplificación de autorizaciones |

### RG 4004/2017 — Locación de Inmuebles

**Art. 1**: Factura electrónica obligatoria para locaciones de inmuebles con destino casa habitación.
**Art. 2**: Intermediarios (administradores) pueden emitir en nombre propio pero deben incluir CUIT y nombre del propietario.
**Art. 3**: En copropiedad, facturar bajo un copropietario (consistente), listando CUITs de los demás.

---

## 3. Campos Requeridos en Factura Electrónica

### A. Identificación

| Campo | Obligatorio |
|-------|-------------|
| Tipo de comprobante (001/006/011/051) | Sí |
| Punto de Venta (4-5 dígitos) | Sí |
| Número de comprobante (8 dígitos) | Sí |
| **CAE** / CAEA | Sí — validez fiscal depende de él |
| Fecha de emisión | Sí |
| Fecha de vencimiento | Opcional |

### B. Emisor

| Campo | Obligatorio |
|-------|-------------|
| CUIT (11 dígitos) | Sí |
| Apellido y Nombre / Razón Social | Sí |
| Domicilio comercial | Sí |
| Condición frente al IVA | Sí |
| N° Ingresos Brutos | Condicional |
| Fecha de inicio de actividades | Sí |

### C. Receptor

| Campo | Factura A | Factura B/C |
|-------|-----------|-------------|
| CUIT | Obligatorio (debe ser RI) | Si >= $5,000 o venta mayorista |
| Nombre | Obligatorio | Condicional |
| Domicilio | Obligatorio | Condicional |
| Condición IVA | Obligatorio | Obligatorio |

### D. Líneas

| Campo |
|-------|
| Descripción |
| Cantidad |
| Unidad de medida |
| Precio unitario (neto de IVA) |
| Subtotal |
| Alícuota IVA (21%, 10.5%, 27%, 0%) |
| Importe IVA |

### E. Totales

| Campo |
|-------|
| Neto gravado por alícuota |
| IVA desglosado por alícuota |
| Neto exento / no gravado |
| Otros impuestos nacionales/provinciales |
| Importe total |

### F. Campos adicionales para consorcios (RG 4004/2017)

| Código RG | Dato |
|-----------|------|
| 17 | Operación a través de intermediario / Directa por propietario |
| 18.1 | CUIT del propietario(s) |
| 18.2 | Nombre del propietario(s) |

### G. Transparencia Fiscal (RG 5614/2024)

Desde diciembre 2024, toda representación gráfica debe incluir:
- **IVA Contenido** (monto de IVA embebido en el total)
- **Otros Impuestos Nacionales Indirectos**

---

## 4. Nota de Crédito y Nota de Débito

### Nota de Crédito

| Códigos | 003 (A) / 008 (B) / 013 (C) |
|---------|---------------------------|

**Cuándo se usa**:
- Devolución de bienes
- Descuentos, bonificaciones post-facturación
- Anulación total/parcial de operación
- Corrección de errores en factura original
- Ajuste por servicios no prestados

**Reglas**:
- Debe referenciar la factura original
- Emitida desde el mismo punto de venta
- Numeración secuencial independiente

### Nota de Débito

| Códigos | 002 (A) / 007 (B) / 012 (C) |
|---------|---------------------------|

**Cuándo se usa**:
- Cargos adicionales no incluidos en factura original
- Ajustes de precio por revisión contractual
- Intereses por pago fuera de término
- Cualquier incremento del monto adeudado

---

## 5. Recibos

| Código | Tipo |
|--------|------|
| 004 | Recibo A (RI → RI) |
| 009 | Recibo B (→ Consumidor Final) |
| 015 | Recibo C (→ Consumidor Final) |

Usados por prestadores de servicios que emiten una factura original por un servicio recurrente (ej. expensas mensuales) y luego emiten Recibos por cada cobro.

---

## 6. Implicancias para el Modelo de Datos

### Entidades base

```
InvoiceHeader
├── tipo_comprobante (001|006|011|051)
├── punto_venta (4-5 dígitos)
├── numero_comprobante (8 dígitos)
├── cae (string)
├── fecha_emision, fecha_vencimiento
├── emisor: {cuit, razon_social, domicilio, condicion_iva, iibb?, inicio_actividades}
├── receptor: {cuit?, razon_social?, domicilio?, condicion_iva}
├── netos e IVA por alícuota
├── importe_total
├── iva_contenido (RG 5614)
├── qr_code (RG 4892)
├── adicionales_rg: {17, 18.1, 18.2} (RG 4004)
├── leyenda: "OPERACIÓN SUJETA A RETENCIÓN" | null
└── status: ACTIVA | ANULADA

InvoiceLine
├── descripcion, cantidad, unidad_medida
├── precio_unitario, subtotal
├── alicuota_iva, importe_iva

NotaCredito / NotaDebito
├── hereda InvoiceHeader
├── comprobante_asociado_tipo + numero
└── motivo (RETURN|DISCOUNT|CANCELLATION|ERROR|INTEREST)

Recibo
├── hereda InvoiceHeader
├── factura_asociada
├── importe_pagado
├── medio_pago
└── fecha_pago
```

### Reglas de validación

- **Factura A**: CUIT receptor obligatorio y debe ser RI válido según ARCA
- **Factura B/C**: CUIT receptor solo si >= $5,000 o venta mayorista
- **CAE**: Requerido para validez fiscal de factura electrónica
- **Punto de venta**: NC/ND deben emitirse desde el mismo punto de venta que la factura original
- **QR**: Todas las representaciones gráficas deben incluir QR (RG 4892/2020)

### Máquina de estados

```
[Generate Expense Period]
        ↓
[Issue Factura B/C to each owner]
        ↓
  [ARCA validates → CAE assigned]
        ↓
[Owner pays → Issue Recibo B/C]
        ↓
[If adjustment needed → Nota Crédito/Débito]
```

---

## Referencias

| RG | Año | Artículos Clave | Tema |
|----|-----|----------------|------|
| 1415 | 2003 | Arts. 1-50, Anexos I-VI | Reglas generales, campos A/B/C/E |
| 4004 | 2017 | Arts. 1-12 | E-factura obligatoria locación inmuebles |
| 4290 | 2018 | Arts. 1-24 | Tabla de modalidades y tipos |
| 4291 | 2018 | Arts. 1-33 | RECE régimen principal |
| 4892 | 2020 | Art. 1 | QR code obligatorio |
| 5614 | 2024 | Arts. 1-15 | Transparencia Fiscal — IVA Contenido |
| 5762 | 2025 | Arts. 1-33 | Reemplaza Factura M; nuevos procedimientos |

Consulta actualizaciones en: https://biblioteca.arca.gob.ar
